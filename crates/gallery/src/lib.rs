//! The gallery view: every component, for the gallery app and its headless
//! screenshots (`cargo xtask shot`), laid out like Astryx's website.

mod site;
mod templates;
mod themes;

use std::{path::PathBuf, rc::Rc, time::Duration};

use gpui_asterism::{prelude::FluentBuilder as _, tokens::custom::ThemeFile, *};

use site::Demo;
pub use site::Page;
pub use templates::Template;
use themes::ThemeEditor;

/// The Markdown example's source.
const MARKDOWN_CUSTOM: &str = "\
An app can draw some of it: math such as $a^2 + b^2 = c^2$ in a line, or a \
block in a language of its own.

```progress
Tests: 80
Docs: 45
```

Text goes on after it.";

/// The time and the level that start each line of a log.
fn log_tokens(code: &str) -> Vec<(std::ops::Range<usize>, CodeTokenKind)> {
    let mut tokens = Vec::new();
    let mut start = 0;
    for line in code.split('\n') {
        let mut at = start;
        for (ix, word) in line.split(' ').take(2).enumerate() {
            let kind = match word {
                _ if ix == 0 => CodeTokenKind::Comment,
                "ERROR" => CodeTokenKind::Keyword,
                "WARN" => CodeTokenKind::Number,
                _ => CodeTokenKind::String,
            };
            tokens.push((at..at + word.len(), kind));
            at += word.len() + 1;
        }
        start += line.len() + 1;
    }
    tokens
}

const OUTLINE_DOCUMENT: &str = "\
## Introduction

This article is Markdown, and the outline beside it is read from its \
headings. It marks the last heading to reach the top.

## Installation

Add the library to your app. [Usage](#usage) says what comes next.

### With Cargo

Run `cargo add` in your project, then build it once.

## Usage

Draw a component where you would draw any other element.

### Themes

Ten themes are bundled, and yours can be a file.

#### Light and dark

Each theme has both, and follows the system unless you choose.

## Questions

Back to the [introduction](#introduction).";

const MARKDOWN: &str = "\
## Releasing a version

Run the checks first, then **tag** the commit; the _pipeline_ does the rest [guide].

- [x] Update the changelog
- [ ] Run `cargo test --workspace`
- [ ] Tag the commit

```rust
fn main() {
    println!(\"released {}\", env!(\"CARGO_PKG_VERSION\"));
}
```

| Step | Where | Minutes |
| :--- | :--- | ---: |
| Build | CI | 6 |
| Publish | crates.io | 1 |

> A release that is hard to undo deserves a second reader.
";

/// Every component, with the state its controlled ones need.
pub struct Gallery {
    /// The page shown.
    page: Page,
    /// The component library's search text.
    component_query: SharedString,
    /// The templates index's category filter.
    template_filter: &'static str,
    /// The scroll positions of the overview and the templates index, which
    /// their preview covers move on the wheel.
    overview_scroll: ScrollHandle,
    templates_scroll: ScrollHandle,
    /// Their wheel glides, shared with the preview covers that take the
    /// wheel for them.
    overview_glide: ScrollGlide,
    templates_glide: ScrollGlide,
    /// The scroll positions of the library's sidebar, the component page
    /// shown (back at the top on each page) and the Dashboard's main column.
    nav_scroll: ScrollHandle,
    page_scroll: ScrollHandle,
    dash_scroll: ScrollHandle,
    /// The Themes page's preview and exports.
    themes_scroll: ScrollHandle,
    /// The library's sidebar, once shown.
    nav: Option<Entity<site::Nav>>,
    /// Whether a narrow window's menu is open.
    menu_open: bool,
    /// The Themes page, once shown or given a file.
    theme_editor: Option<Entity<ThemeEditor>>,
    /// Where each overview tile was last painted, and the overview's scroll
    /// offset then: a tile out of view is only its link, since laying out
    /// every component's example made each scrolled frame slow.
    tile_tops: site::TileTops,
    /// The Outline example's article, which its outline follows.
    outline_headings: MarkdownHeadings,
    /// The AI Chat template, once shown.
    ai_chat: Option<Entity<templates::AiChat>>,
    contact_form: Option<Entity<templates::ContactForm>>,
    file_explorer: Option<Entity<templates::FileExplorer>>,
    kanban_board: Option<Entity<templates::KanbanBoard>>,
    login_card: Option<Entity<templates::LoginPage>>,
    login_split: Option<Entity<templates::LoginPage>>,
    settings_panels: Option<Entity<templates::SettingsPanels>>,
    /// The Dashboard template's state.
    dash_range: SharedString,
    dash_nav: SharedString,
    /// The Login template's state.
    login_email: SharedString,
    login_password: SharedString,
    login_remember: bool,
    login_signed_in: bool,
    clicks: usize,
    /// How often the Markdown example was streamed.
    markdown_replays: usize,
    notifications: bool,
    /// Whether the CommentPin example's thread is open.
    pin_open: bool,
    /// The ChatComposer example: the files attached, the last message sent
    /// and whether it is being answered.
    composer_files: Vec<&'static str>,
    composer_sent: SharedString,
    composer_answering: bool,
    /// The ChatLayout example: who wrote each message, and what, and the
    /// answer under way.
    conversation: Vec<(ChatMessageSender, SharedString)>,
    conversation_answer: Option<Task<()>>,
    compact: bool,
    backups: bool,
    terms: bool,
    newsletter: bool,
    contact: SharedString,
    density: SharedString,
    view: SharedString,
    range: SharedString,
    section: SharedString,
    layout: SharedString,
    topic: SharedString,
    name: SharedString,
    email: SharedString,
    password: SharedString,
    bio: SharedString,
    note: SharedString,
    seats: Option<f64>,
    /// When the build the gallery's Timer measures began.
    build_started: std::time::SystemTime,
    /// How often the gallery's clickable cards were activated.
    card_opens: usize,
    /// The Stepper examples' active step.
    checkout_step: usize,
    /// The Calendar, DateInput and DateRangeInput examples' dates.
    due: Option<Date>,
    launch: Option<Date>,
    stay: Option<DateRange>,
    report: Option<DateRange>,
    /// The TimeInput examples' times.
    start: Option<Time>,
    lap: Option<Time>,
    /// The DateTimeInput examples' dates and times.
    meeting: Option<DateTime>,
    departure: Option<DateTime>,
    /// The file open in the TreeList example.
    open_file: SharedString,
    /// The gallery's selected selectable cards, by id.
    selected_cards: std::collections::HashSet<&'static str>,
    /// The SelectableCardGroup examples' chosen plan and add-ons.
    plan: Vec<SharedString>,
    addons: Vec<SharedString>,
    support: Vec<SharedString>,
    /// The removable tokens still shown: id, label and color.
    tags: Vec<(&'static str, &'static str, TokenColor)>,
    /// How often the gallery's clickable token was activated.
    token_clicks: usize,
    /// The checked values of the gallery's CheckboxList.
    channels: Vec<SharedString>,
    budget: Option<f64>,
    results_page: usize,
    results_page_size: usize,
    slide: usize,
    feed_page: usize,
    events_page: usize,
    details_open: bool,
    welcome_dismissed: bool,
    /// Whether the Toast example's two cards are still shown.
    archived_toast: bool,
    error_toast: bool,
    details: bool,
    list_selected: SharedString,
    groceries: Vec<&'static str>,
    delete_dialog: bool,
    /// The AlertDialog example's state, and how often it deleted.
    alert_open: bool,
    alert_deletes: usize,
    /// The CommandPalette example's state, and the last command run.
    palette_open: bool,
    palette_ran: Option<SharedString>,
    /// The Typeahead examples' values.
    on_watch: Option<SearchableItem>,
    berth: Option<SearchableItem>,
    /// The PowerSearch example's filters.
    voyages: Vec<PowerSearchFilter>,
    /// The Tokenizer examples' values.
    boarding: Vec<SearchableItem>,
    cargo: Vec<SearchableItem>,
    /// The TransferList example's value.
    columns: Vec<SharedString>,
    /// The ComplexSelector example's value.
    mooring: SharedString,
    /// The FileInput examples' values.
    license: Vec<PathBuf>,
    logs: Vec<PathBuf>,
    /// The Drawer example: the host shown, whether it is open, its edge
    /// and its scrim.
    drawer_host: usize,
    drawer_open: bool,
    /// The Lightbox example: whether it is open, and its photo.
    lightbox_open: bool,
    lightbox_index: usize,
    drawer_start: bool,
    drawer_scrim: bool,
    /// The BottomSheet example: which of its sheets are open (crossings,
    /// confirmation, notices), and the crossing picked.
    sheets: [bool; 3],
    crossing: usize,
    /// The Thumbnail example's attachments left, and the one last opened.
    thumbnails: Vec<usize>,
    thumbnail_opened: Option<&'static str>,
    rename_dialog: bool,
    last_action: SharedString,
    show_owner: bool,
    show_size: bool,
    sort: SharedString,
    fruit: Option<SharedString>,
    timezone: Option<SharedString>,
    teams: Vec<SharedString>,
    team_options: Vec<SharedString>,
    sort_by: SharedString,
    reviewer: SharedString,
    nav_selected: SharedString,
    /// The AppShell examples' page.
    shell_page: SharedString,
    /// The TopNav examples' page.
    top_page: SharedString,
    top_harbor: SharedString,
    /// The SideNav example's workspace.
    workspace: SharedString,
    nav_collapsed: bool,
    overflow_room: f32,
    slider_volume: f32,
    slider_range: (f32, f32),
    slider_gain: f32,
    resize_sidebar: ResizableState,
    resize_inspector: ResizableState,
    resize_console: ResizableState,
    table_density: TableDensity,
    table_sort: Vec<TableSortEntry>,
    table_selected: Vec<SharedString>,
    pinned: bool,
    view_mode: Vec<SharedString>,
    formatting: Vec<SharedString>,
    table_expanded: Vec<SharedString>,
    table_columns: Vec<SharedString>,
    table_collapsed: Vec<SharedString>,
    tree_expanded: Vec<SharedString>,
    load_shown: usize,
    load_busy: bool,
    column_widths: Vec<(SharedString, f32)>,
    table_filters: Vec<(SharedString, TableFilterValue)>,
    filter_variant: TableFilterVariant,
}

impl Default for Gallery {
    fn default() -> Self {
        Self::new()
    }
}

impl Gallery {
    /// The gallery's removable tokens: id, label and color.
    const TAGS: [(&'static str, &'static str, TokenColor); 5] = [
        ("tag-design", "Design", TokenColor::Purple),
        ("tag-frontend", "Frontend", TokenColor::Blue),
        ("tag-research", "Research", TokenColor::Teal),
        ("tag-blocked", "Blocked", TokenColor::Red),
        ("tag-archived", "Archived", TokenColor::Gray),
    ];

    #[must_use]
    pub fn new() -> Self {
        Self {
            page: Page::default(),
            component_query: SharedString::default(),
            template_filter: "All",
            overview_scroll: ScrollHandle::new(),
            templates_scroll: ScrollHandle::new(),
            overview_glide: ScrollGlide::new(),
            templates_glide: ScrollGlide::new(),
            nav_scroll: ScrollHandle::new(),
            page_scroll: ScrollHandle::new(),
            dash_scroll: ScrollHandle::new(),
            themes_scroll: ScrollHandle::new(),
            nav: None,
            menu_open: false,
            theme_editor: None,
            ai_chat: None,
            contact_form: None,
            file_explorer: None,
            kanban_board: None,
            login_card: None,
            login_split: None,
            settings_panels: None,
            tile_tops: site::TileTops::default(),
            outline_headings: MarkdownHeadings::new(&ScrollHandle::new()),
            dash_range: "30d".into(),
            dash_nav: "dashboard".into(),
            login_email: "ada@acme.dev".into(),
            login_password: SharedString::default(),
            login_remember: true,
            login_signed_in: false,
            clicks: 0,
            markdown_replays: 0,
            notifications: true,
            pin_open: false,
            composer_files: COMPOSER_FILES.to_vec(),
            composer_sent: SharedString::default(),
            composer_answering: false,
            conversation: CONVERSATION
                .iter()
                .map(|&(sender, text)| (sender, text.into()))
                .collect(),
            conversation_answer: None,
            compact: false,
            backups: false,
            terms: true,
            newsletter: false,
            contact: "email".into(),
            density: "comfortable".into(),
            view: "week".into(),
            range: "30d".into(),
            section: "overview".into(),
            layout: "grid".into(),
            topic: "security".into(),
            name: "Ada Lovelace".into(),
            email: "ada@example".into(),
            password: "hunter2".into(),
            bio: "Mathematician and writer.\nFirst to publish an algorithm for a machine.".into(),
            note: "The engine weaves algebraic patterns as the loom weaves flowers.".into(),
            seats: Some(4.0),
            build_started: std::time::SystemTime::now() - std::time::Duration::from_secs(3725),
            card_opens: 0,
            checkout_step: 1,
            due: None,
            launch: Some(Date::constant(2026, 6, 24)),
            start: Some(Time::constant(14, 30, 0, 0)),
            lap: None,
            meeting: Some(DateTime::constant(2026, 6, 18, 14, 30, 0, 0)),
            departure: None,
            stay: Some(DateRange::new(
                Date::constant(2026, 6, 24),
                Date::constant(2026, 7, 7),
            )),
            report: Some(DateRange::new(
                Date::constant(2026, 6, 1),
                Date::constant(2026, 6, 19),
            )),
            open_file: "button.rs".into(),
            selected_cards: ["selectable-pro"].into_iter().collect(),
            plan: vec!["pro".into()],
            addons: vec!["backups".into()],
            support: vec!["priority".into()],
            tags: Self::TAGS.to_vec(),
            token_clicks: 0,
            channels: vec!["email".into()],
            budget: Some(1250.0),
            results_page: 3,
            results_page_size: 10,
            slide: 2,
            feed_page: 1,
            events_page: 1,
            details_open: true,
            welcome_dismissed: false,
            archived_toast: true,
            error_toast: true,
            details: false,
            list_selected: "inbox".into(),
            groceries: vec!["Milk", "Eggs", "Bread", "Coffee"],
            delete_dialog: false,
            alert_open: false,
            alert_deletes: 0,
            palette_open: false,
            palette_ran: None,
            on_watch: Some(SearchableItem::new("grace", "Grace Hopper")),
            berth: None,
            voyages: vec![PowerSearchFilter::new(
                "status",
                "is",
                PowerSearchValue::Enum("sea".into()),
            )],
            boarding: [
                ("ada", "Ada Lovelace"),
                ("grace", "Grace Hopper"),
                ("katherine", "Katherine Johnson"),
            ]
            .map(|(id, name)| SearchableItem::new(id, name))
            .into(),
            cargo: vec![SearchableItem::new("Fragile", "Fragile")],
            columns: vec!["ship".into(), "status".into(), "departs".into()],
            mooring: "North 2".into(),
            license: vec!["captains-license.pdf".into()],
            logs: Vec::new(),
            drawer_host: 0,
            drawer_open: false,
            lightbox_open: false,
            lightbox_index: 0,
            drawer_start: false,
            drawer_scrim: true,
            sheets: [false; 3],
            crossing: 0,
            thumbnails: (0..PICTURES.len()).collect(),
            thumbnail_opened: None,
            rename_dialog: false,
            last_action: "none".into(),
            show_owner: true,
            show_size: false,
            sort: "newest".into(),
            fruit: Some("apple".into()),
            timezone: Some("utc".into()),
            teams: vec!["Design".into(), "Research".into()],
            team_options: ["Design", "Engineering", "Marketing", "Research", "Sales"]
                .map(SharedString::from)
                .into(),
            sort_by: "Newest".into(),
            reviewer: "Ada Lovelace".into(),
            nav_selected: "dashboard".into(),
            shell_page: SHELL_PAGES[0].into(),
            top_page: "Arrivals".into(),
            top_harbor: "North harbor".into(),
            workspace: "Asterism".into(),
            nav_collapsed: false,
            overflow_room: 300.0,
            slider_volume: 60.0,
            slider_range: (25.0, 75.0),
            slider_gain: 40.0,
            resize_sidebar: ResizableState::new(180.0),
            resize_inspector: ResizableState::new(160.0),
            resize_console: ResizableState::new(64.0),
            table_density: TableDensity::Balanced,
            table_sort: vec![TableSortEntry::ascending("name")],
            table_selected: vec!["ada".into()],
            pinned: true,
            view_mode: vec!["grid".into()],
            formatting: vec!["bold".into()],
            table_expanded: vec!["ada".into()],
            table_columns: vec!["name".into(), "role".into(), "score".into()],
            table_collapsed: vec!["Research".into()],
            tree_expanded: vec!["src".into()],
            load_shown: 3,
            load_busy: false,
            column_widths: Vec::new(),
            table_filters: vec![(
                "status".into(),
                TableFilterValue::Choices(vec!["paid".into(), "pending".into()]),
            )],
            filter_variant: TableFilterVariant::Popover,
        }
    }

    /// The page shown.
    #[must_use]
    pub fn page(&self) -> &Page {
        &self.page
    }

    /// Where the page shown is scrolled to.
    #[must_use]
    pub fn scroll(&self) -> &ScrollHandle {
        match self.page {
            Page::Components(None) => &self.overview_scroll,
            Page::Components(Some(_)) => &self.page_scroll,
            Page::Templates(Some(Template::Dashboard)) => &self.dash_scroll,
            Page::Templates(_) => &self.templates_scroll,
            Page::Themes => &self.themes_scroll,
        }
    }

    /// The gallery opened on `page`.
    #[must_use]
    pub fn with_page(mut self, page: Page) -> Self {
        self.page = page;
        self
    }

    /// The gallery drawn with a JSON theme, again at each save, which the
    /// Themes page then edits. `on_load` hears of each load.
    #[must_use]
    pub fn with_theme_file(
        mut self,
        path: impl Into<PathBuf>,
        cx: &mut Context<'_, Self>,
        on_load: impl Fn(Result<(), tokens::custom::ThemeFileError>) + 'static,
    ) -> Self {
        let path = path.into();
        let editor = self.theme_editor(cx);
        Theme::watch_file(path.clone(), cx, move |loaded, cx| {
            on_load(loaded.and_then(|()| {
                let file = ThemeFile::read(&path)?;
                editor.update(cx, |editor, cx| editor.open(file, cx))
            }));
        })
        .detach();
        self
    }

    fn theme_editor(&mut self, cx: &mut Context<'_, Self>) -> Entity<ThemeEditor> {
        let scroll = &self.themes_scroll;
        self.theme_editor
            .get_or_insert_with(|| cx.new(|cx| ThemeEditor::new(scroll.clone(), cx)))
            .clone()
    }
}

fn row() -> Div {
    div().flex().flex_wrap().items_center().gap_3()
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tooltip_page = self.page == Page::Components(Some("Tooltip".into()));
        let hover_card_page = self.page == Page::Components(Some("HoverCard".into()));
        let t = cx.tokens();
        let clicks = self.clicks;
        let shown = self.shown_demos();

        let buttons = shown.has("Button").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    row()
                        .child(
                            Button::new("primary", "Primary")
                                .variant(ButtonVariant::Primary)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.clicks += 1;
                                    cx.notify();
                                })),
                        )
                        .child(Button::new("secondary", "Secondary"))
                        .child(Button::new("ghost", "Ghost").variant(ButtonVariant::Ghost))
                        .child(
                            Button::new("destructive", "Delete")
                                .variant(ButtonVariant::Destructive),
                        )
                        .child(
                            Button::new("disabled", "Disabled")
                                .variant(ButtonVariant::Primary)
                                .disabled(true),
                        ),
                )
                .child(
                    row()
                        .child(Button::new("sm", "Small").size(ElementSize::Sm))
                        .child(Button::new("md", "Medium"))
                        .child(Button::new("lg", "Large").size(ElementSize::Lg))
                        .child(
                            Button::new("elevated", "Elevated")
                                .variant(ButtonVariant::Primary)
                                .elevation(Elevation::Med),
                        )
                        .child(
                            Button::new("inbox", "Inbox")
                                .child(Badge::new(clicks.to_string()).variant(BadgeVariant::Info)),
                        ),
                )
                .child(
                    row()
                        .child(Button::new("new", "New").icon("+"))
                        .child(IconButton::new("add", "Add", "+").tooltip("Add an item"))
                        .child(
                            IconButton::new("remove", "Remove", "×")
                                .variant(ButtonVariant::Ghost)
                                .size(ElementSize::Sm)
                                .tooltip("Remove the item"),
                        )
                        .child(
                            Button::new("source", "Astryx source")
                                .variant(ButtonVariant::Ghost)
                                .href("https://github.com/meta/astryx")
                                .tooltip("Opens in your browser"),
                        ),
                )
                .child(
                    row()
                        .child(
                            Button::new("saving", "Saving")
                                .variant(ButtonVariant::Primary)
                                .loading(true),
                        )
                        .child(Button::new("refreshing", "Refresh").icon("↻").loading(true))
                        .child(IconButton::new("busy", "Upload", "+").loading(true)),
                )
                .child(
                    Text::new(format!("Primary clicked {clicks} times"))
                        .role(TextRole::Supporting)
                        .color(TextColor::Secondary),
                )
        });

        let button_groups = shown.has("ButtonGroup").then(|| {
            row()
                .items_start()
                .child(
                    ButtonGroup::new("clipboard", "Clipboard")
                        .child(Button::new("copy", "Copy"))
                        .child(Button::new("cut", "Cut"))
                        .child(Button::new("paste", "Paste")),
                )
                .child(
                    ButtonGroup::new("approve", "Approve")
                        .elevation(Elevation::Low)
                        .child(Button::new("allow", "Allow once").variant(ButtonVariant::Primary))
                        .child(
                            IconButton::new("allow-options", "Allow options", "▾")
                                .variant(ButtonVariant::Primary)
                                .tooltip("More ways to allow"),
                        ),
                )
                .child(
                    ButtonGroup::new("zoom", "Zoom")
                        .size(ElementSize::Sm)
                        .child(IconButton::new("zoom-in", "Zoom in", "+"))
                        .child(IconButton::new("zoom-out", "Zoom out", "−")),
                )
                .child(
                    ButtonGroup::new("history", "History")
                        .orientation(Axis::Vertical)
                        .child(Button::new("undo", "Undo").variant(ButtonVariant::Ghost))
                        .child(Button::new("redo", "Redo").variant(ButtonVariant::Ghost)),
                )
                .child(
                    ButtonGroup::new("align", "Alignment")
                        .disabled(true)
                        .child(Button::new("left", "Left"))
                        .child(Button::new("right", "Right")),
                )
        });

        let toggle_buttons = shown.has("ToggleButton").then(|| {
            row()
                .items_start()
                .child(
                    ToggleButton::new("pin", "Pin")
                        .icon("☆")
                        .pressed_icon("★")
                        .pressed(self.pinned)
                        .on_change(cx.listener(|this, pressed: &bool, _, cx| {
                            this.pinned = *pressed;
                            cx.notify();
                        })),
                )
                .child(
                    ToggleButtonGroup::new("view-mode", "View mode")
                        .value(self.view_mode.clone())
                        .on_change(cx.listener(|this, value: &[SharedString], _, cx| {
                            this.view_mode = value.to_vec();
                            cx.notify();
                        }))
                        .child(ToggleButton::new("view-list", "List").value("list"))
                        .child(ToggleButton::new("view-grid", "Grid").value("grid"))
                        .child(ToggleButton::new("view-board", "Board").value("board")),
                )
                .child(
                    ToggleButtonGroup::new("formatting", "Formatting")
                        .kind(ToggleButtonGroupType::Multiple)
                        .size(ElementSize::Sm)
                        .value(self.formatting.clone())
                        .on_change(cx.listener(|this, value: &[SharedString], _, cx| {
                            this.formatting = value.to_vec();
                            cx.notify();
                        }))
                        .children(
                            [
                                ("bold", "Bold", "B"),
                                ("italic", "Italic", "I"),
                                ("underline", "Underline", "U"),
                            ]
                            .map(|(value, label, icon)| {
                                ToggleButton::new(value, label)
                                    .icon(icon)
                                    .icon_only(true)
                                    .tooltip(label)
                                    .value(value)
                            }),
                        ),
                )
                .child(
                    ToggleButtonGroup::new("align-text", "Alignment")
                        .orientation(Axis::Vertical)
                        .disabled(true)
                        .value(["left"])
                        .child(ToggleButton::new("align-left", "Left").value("left"))
                        .child(ToggleButton::new("align-center", "Center").value("center")),
                )
        });

        let typography = shown.has("Typography").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(Text::new("Display").role(TextRole::Display2))
                .children((1..=6).map(|level| Heading::new(level, format!("Heading {level}"))))
                .child(Text::new("Large text for introductions.").role(TextRole::Large))
                .child(Text::new(
                    "Body text is the default for running copy and descriptions.",
                ))
                .child(
                    Text::new("Supporting text adds detail.")
                        .role(TextRole::Supporting)
                        .color(TextColor::Secondary),
                )
                .child(Text::new("Accent text").color(TextColor::Accent))
                .child(Text::new("Disabled text").color(TextColor::Disabled))
                .child(
                    Text::new("let tokens = themes::DEFAULT.tokens(Mode::Dark);")
                        .role(TextRole::Code),
                )
                .child(
                    row()
                        .child(
                            Text::new("Was $40")
                                .strikethrough(true)
                                .color(TextColor::Secondary),
                        )
                        .child(Text::new("$32").weight(TextWeight::Bold).size(TextSize::Lg))
                        .child(Text::new("1,111.11").tabular_numbers(true)),
                )
                .child(
                    Text::new(
                        "Long descriptions can stop after two lines and end in an ellipsis, so a \
                     list of cards keeps an even height however much each one says.",
                    )
                    .max_lines(2)
                    .w(px(280.)),
                )
                .child(
                    Text::new(
                        "Drag over this text, or double click a word, and copy it: text is \
                     selectable when it asks to be.",
                    )
                    .selectable("typography-selectable")
                    .w(px(280.)),
                )
        });

        let badges = shown.has("Badge").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    row()
                        .child(Badge::new("Neutral"))
                        .child(Badge::new("Info").variant(BadgeVariant::Info))
                        .child(Badge::new("Success").variant(BadgeVariant::Success))
                        .child(Badge::new("Warning").variant(BadgeVariant::Warning))
                        .child(
                            Badge::new("Syncing").variant(BadgeVariant::Info).icon(
                                Spinner::new("badge-sync")
                                    .size(SpinnerSize::Sm)
                                    .shade(SpinnerShade::Inherit),
                            ),
                        )
                        .child(Badge::new("Error").variant(BadgeVariant::Error)),
                )
                .child(
                    row().children(
                        [
                            ("Blue", BadgeVariant::Blue),
                            ("Cyan", BadgeVariant::Cyan),
                            ("Green", BadgeVariant::Green),
                            ("Orange", BadgeVariant::Orange),
                            ("Pink", BadgeVariant::Pink),
                            ("Purple", BadgeVariant::Purple),
                            ("Red", BadgeVariant::Red),
                            ("Teal", BadgeVariant::Teal),
                            ("Yellow", BadgeVariant::Yellow),
                        ]
                        .map(|(label, variant)| Badge::new(label).variant(variant)),
                    ),
                )
        });

        let tokens = shown.has("Token").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    row()
                        .flex_wrap()
                        .children(self.tags.iter().map(|&(id, label, color)| {
                            Token::new(id, label).color(color).on_remove(cx.listener(
                                move |this, _, _, cx| {
                                    this.tags.retain(|tag| tag.0 != id);
                                    cx.notify();
                                },
                            ))
                        }))
                        .when(self.tags.is_empty(), |this| {
                            this.child(
                                Button::new("tags-reset", "Restore tags")
                                    .size(ElementSize::Sm)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.tags = Gallery::TAGS.to_vec();
                                        cx.notify();
                                    })),
                            )
                        }),
                )
                .child(
                    row()
                        .child(Token::new("token-sm", "Small").size(ElementSize::Sm))
                        .child(Token::new("token-md", "Medium"))
                        .child(Token::new("token-lg", "Large").size(ElementSize::Lg))
                        .child(
                            Token::new("token-syncing", "Syncing")
                                .color(TokenColor::Blue)
                                .icon(
                                    Spinner::new("token-sync")
                                        .size(SpinnerSize::Sm)
                                        .shade(SpinnerShade::Inherit),
                                ),
                        )
                        .child(
                            Token::new("token-owners", "Owners")
                                .end_content(Badge::new("3").variant(BadgeVariant::Info)),
                        ),
                )
                .child(
                    row()
                        .child(
                            Token::new("token-click", format!("Clicked {}", self.token_clicks))
                                .color(TokenColor::Purple)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.token_clicks += 1;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Token::new("token-link", "Astryx")
                                .color(TokenColor::Teal)
                                .href("https://github.com/meta/astryx"),
                        )
                        .child(
                            Token::new("token-disabled", "Disabled")
                                .disabled(true)
                                .on_click(|_, _, _| {})
                                .on_remove(|_, _, _| {}),
                        )
                        .child(
                            Token::new("token-narrow", "Infrastructure")
                                .on_remove(|_, _, _| {})
                                .max_w(px(96.)),
                        ),
                )
        });
        let shortcuts = shown.has("Kbd").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    row()
                        .child(Kbd::new("mod+k"))
                        .child(Kbd::new("mod+shift+p"))
                        .child(Kbd::new("alt+enter"))
                        .child(Kbd::new("esc")),
                )
                .child(
                    row()
                        .child(Kbd::new("up+down+left+right"))
                        .child(Kbd::new("shift+plus"))
                        .child(Kbd::new("ctrl+backspace"))
                        .child(Kbd::new("tab")),
                )
        });

        let quotes = shown.has("Blockquote").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .max_w(px(420.0))
                .child(Blockquote::new().child("Simplicity is prerequisite for reliability."))
                .child(
                    Blockquote::new()
                        .child(
                            "Perfection is achieved not when there is nothing more to add, \
                         but when there is nothing left to take away.",
                        )
                        .cite("Antoine de Saint-Exupéry"),
                )
        });

        let codes = shown.has("Code").then(|| {
            row()
                .child(Code::new("cargo run"))
                .child(Code::new("--theme matcha").color(CodeColor::Secondary))
                .child(Code::new("fn main()").size(CodeSize::Inherit))
        });

        let code_blocks = shown.has("CodeBlock").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    CodeBlock::new(
                        "code-rust",
                        "fn main() {\n    // Select a few lines, or copy them all.\n    \
                         let port = 8080;\n    println!(\"listening on {port}\");\n}",
                    )
                    .language("rust")
                    .title("src/main.rs")
                    .line_numbers(true)
                    .highlight_lines([3]),
                )
                .child(
                    CodeBlock::new(
                        "code-json",
                        "{\"name\": \"ocean\", \"radius\": 8, \"dense\": false}",
                    )
                    .language("json"),
                )
                .child(
                    CodeBlock::new(
                        "code-diff",
                        "@@ -12,4 +12,5 @@ fn main()\n     let mut server = Server::new();\n\
                         -    server.listen(80);\n+    let port = 8080;\n\
                         +    server.listen(port);\n     server.run()\n",
                    )
                    .language("rust")
                    .title("src/main.rs")
                    .diff(true),
                )
                .child(CodeBlock::new("code-plain", "cargo run -- --theme matcha"))
                .child(
                    CodeBlock::new(
                        "code-own",
                        "12:04:07 INFO  listening on port 8080\n\
                         12:04:09 WARN  no certificate, using HTTP\n\
                         12:05:31 ERROR connection reset by peer",
                    )
                    .title("A language of the app's own")
                    .language(CodeLanguage::new("log", log_tokens)),
                )
        });

        let markdown = shown.has("Markdown").then(|| {
            let replays = self.markdown_replays;
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .child(
                    // Another document each time, which streams from its
                    // start.
                    Markdown::new(("markdown", replays), MARKDOWN)
                        .streaming(replays > 0)
                        .sources([(
                            "guide",
                            MarkdownSource::new("Release guide").url("https://github.com"),
                        )]),
                )
                .child(
                    Button::new("markdown-replay", "Stream it").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.markdown_replays += 1;
                            cx.notify();
                        },
                    )),
                )
                .child(
                    // Its `progress` block and its math are drawn here.
                    Markdown::new("markdown-custom", MARKDOWN_CUSTOM)
                        .render_code(|code, _, _| {
                            let is_progress = code.language().is_some_and(|it| it == "progress");
                            is_progress.then(|| {
                                let bars = code.code().lines().filter_map(|line| {
                                    let (label, percent) = line.split_once(':')?;
                                    let percent = percent.trim().parse().ok()?;
                                    let label = label.to_owned();
                                    Some(ProgressBar::new(label.clone(), label).value(percent))
                                });
                                Card::new().child(VStack::new().gap(SpacingStep::S3).children(bars))
                            })
                        })
                        .render_math(|math, _, _| {
                            Text::new(math.value().replace("^2", "²")).italic()
                        }),
                )
        });

        let centers = shown.has("Center").then(|| {
            row()
                .child(
                    Center::new()
                        .w(px(160.0))
                        .h(px(80.0))
                        .bg(cx.tokens().color.background_muted.hsla())
                        .child(Spinner::new("center-spinner")),
                )
                .child(
                    Center::new()
                        .axis(CenterAxis::Vertical)
                        .w(px(160.0))
                        .h(px(80.0))
                        .padding(SpacingStep::S3)
                        .bg(cx.tokens().color.background_muted.hsla())
                        .child(Badge::new("Vertical")),
                )
        });

        let ratios = shown.has("AspectRatio").then(|| {
            row()
                .items_start()
                .child(
                    div().w(px(200.0)).child(
                        AspectRatio::new(16.0 / 9.0)
                            .fit(AspectRatioFit::Center)
                            .bg(cx.tokens().color.background_muted.hsla())
                            .child(Badge::new("16:9")),
                    ),
                )
                .child(
                    div().w(px(112.0)).child(
                        AspectRatio::new(1.0)
                            .fit(AspectRatioFit::Center)
                            .bg(cx.tokens().color.background_muted.hsla())
                            .child(Badge::new("1:1")),
                    ),
                )
        });

        let carousels = shown.has("Carousel").then(|| {
            const PORTS: [(&str, &str); 7] = [
                ("Lisbon", "Two nights in the old harbor"),
                ("Funchal", "Gardens above the sea"),
                ("Las Palmas", "Fresh water and fruit"),
                ("Mindelo", "Music along the quay"),
                ("Recife", "First land after the crossing"),
                ("Salvador", "A week ashore"),
                ("Santos", "The end of the line"),
            ];
            let ports = || {
                PORTS.map(|(port, note)| {
                    Card::new().w(px(220.0)).child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(Heading::new(4, port))
                            .child(Text::new(note).color(TextColor::Secondary)),
                    )
                })
            };
            let handle = CarouselHandle::new();
            let last = handle.clone();
            div()
                .w(px(560.0))
                .max_w_full()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    Carousel::new("ports")
                        .label("Ports of call")
                        .gap(SpacingStep::S3)
                        .has_snap(true)
                        .handle(&handle)
                        .children(ports()),
                )
                .child(
                    row()
                        .child(
                            Button::new("first-port", "First port")
                                .on_click(move |_, window, cx| handle.scroll_to(0, window, cx)),
                        )
                        .child(Button::new("last-port", "Last port").on_click(
                            move |_, window, cx| last.scroll_to(PORTS.len() - 1, window, cx),
                        )),
                )
                .child(
                    Carousel::new("ports-loop")
                        .label("Ports of call, around and around")
                        .gap(SpacingStep::S3)
                        .padding(SpacingStep::S4)
                        .has_loop(true)
                        .children(ports()),
                )
        });

        let overflow_room = self.overflow_room;
        let overflow_lists = shown.has("OverflowList").then(|| {
            const ACTIONS: [&str; 6] = ["Save", "Share", "Duplicate", "Export", "Archive", "Print"];
            const TEAMS: [&str; 9] = [
                "Design",
                "Research",
                "Engineering",
                "Marketing",
                "Finance",
                "Operations",
                "Legal",
                "Support",
                "Sales",
            ];
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_4()
                .w_full()
                .child(
                    Slider::new("overflow-room", "Width")
                        .value(overflow_room)
                        .min(120.0)
                        .max(560.0)
                        .width(px(300.0))
                        .format_value(|v| SharedString::from(format!("{v:.0}px")))
                        .on_change(cx.listener(|this, next: &SliderValue, _, cx| {
                            this.overflow_room = next.end();
                            cx.notify();
                        })),
                )
                .child(
                    div().w(px(overflow_room)).max_w_full().child(
                        OverflowList::new("overflow-actions")
                            .children(ACTIONS.map(|name| Button::new(name, name)))
                            .overflow_renderer(|folded, _, _| {
                                DropdownMenu::new("overflow-more")
                                    .button(
                                        Button::new(
                                            "overflow-more-button",
                                            format!("+{}", folded.len()),
                                        )
                                        .variant(ButtonVariant::Ghost),
                                    )
                                    .children(
                                        folded
                                            .iter()
                                            .map(|&place| DropdownMenuItem::new(ACTIONS[place])),
                                    )
                            }),
                    ),
                )
                .child(
                    div().w(px(overflow_room)).max_w_full().child(
                        OverflowList::new("overflow-teams")
                            .max_rows(2)
                            .children(TEAMS.map(|name| Token::new(name, name)))
                            .overflow_renderer(|folded, _, _| {
                                Token::new("overflow-count", format!("+{}", folded.len()))
                            }),
                    ),
                )
        });

        let overlay_media = || {
            div()
                .w(px(200.0))
                .h(px(120.0))
                .rounded(px(cx.tokens().radius.container))
                .bg(cx.tokens().color.background_muted.hsla())
        };
        let overlay_radius = px(cx.tokens().radius.container);
        let overlays = shown.has("Overlay").then(|| {
            row()
                .items_start()
                .child(
                    Overlay::new(
                        "overlay-always",
                        Button::new("overlay-view", "Quick view").variant(ButtonVariant::Ghost),
                    )
                    .radius(overlay_radius)
                    .child(overlay_media()),
                )
                .child(
                    Overlay::new("overlay-hover", Text::new("Hover or focus to see me"))
                        .show_on(OverlayShowOn::Hover)
                        .position(OverlayPosition::Bottom)
                        .align(OverlayAlign::Start)
                        .radius(overlay_radius)
                        .child(overlay_media()),
                )
                .child(
                    Overlay::new("overlay-light", Text::new("Draft"))
                        .scrim(OverlayScrim::Light)
                        .align(OverlayAlign::Center)
                        .radius(overlay_radius)
                        .child(overlay_media()),
                )
        });
        let empty_states = shown.has("EmptyState").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    Card::new().child(
                        EmptyState::new("No projects yet")
                            .description("A project keeps your files and your team in one place.")
                            .action(Button::new("empty-create", "Create project"))
                            .action(
                                Button::new("empty-import", "Import")
                                    .variant(ButtonVariant::Secondary),
                            ),
                    ),
                )
                .child(
                    Card::new().child(
                        EmptyState::new("No results")
                            .description("Try another search.")
                            .compact(true),
                    ),
                )
        });

        let avatars = shown.has("Avatar").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    row()
                        .child(
                            Avatar::new("av-xsm")
                                .name("Ada Lovelace")
                                .size(AvatarSize::Xsm),
                        )
                        .child(
                            Avatar::new("av-sm")
                                .name("Alan Turing")
                                .size(AvatarSize::Sm),
                        )
                        .child(Avatar::new("av-md").name("Grace Hopper"))
                        .child(
                            Avatar::new("av-lg")
                                .name("Linus Torvalds")
                                .size(AvatarSize::Lg),
                        )
                        .child(Avatar::new("av-icon").size(AvatarSize::Lg))
                        .child(
                            Avatar::new("av-rounded")
                                .name("Margaret Hamilton")
                                .size(AvatarSize::Lg)
                                .shape(AvatarShape::Rounded),
                        )
                        .child(
                            Avatar::new("av-square")
                                .name("Katherine Johnson")
                                .size(AvatarSize::Lg)
                                .shape(AvatarShape::Square),
                        ),
                )
                .child(
                    row()
                        .child(
                            Avatar::new("av-online")
                                .name("Grace Hopper")
                                .status(AvatarStatusDot::new().label("Online")),
                        )
                        .child(
                            Avatar::new("av-away")
                                .name("Alan Turing")
                                .size(AvatarSize::Lg)
                                .status(
                                    AvatarStatusDot::new()
                                        .variant(AvatarStatusDotVariant::Neutral)
                                        .label("Away"),
                                ),
                        )
                        .child(
                            Avatar::new("av-busy")
                                .name("Ada Lovelace")
                                .size(AvatarSize::Xl)
                                .status(
                                    AvatarStatusDot::new()
                                        .variant(AvatarStatusDotVariant::Error)
                                        .label("Busy"),
                                ),
                        )
                        .child(
                            Avatar::new("av-syncing")
                                .name("Linus Torvalds")
                                .size(AvatarSize::Xl)
                                .shape(AvatarShape::Rounded)
                                .status(
                                    AvatarStatusDot::new().label("Syncing").icon(
                                        Spinner::new("av-syncing-spinner")
                                            .size(SpinnerSize::Sm)
                                            .shade(SpinnerShade::Inherit),
                                    ),
                                ),
                        )
                        .child(
                            Avatar::new("av-link")
                                .name("Astryx")
                                .size(AvatarSize::Lg)
                                .href("https://github.com/meta/astryx"),
                        ),
                )
                .child({
                    let team = [
                        "Ada Lovelace",
                        "Grace Hopper",
                        "Alan Turing",
                        "Linus Torvalds",
                        "Margaret Hamilton",
                        "Katherine Johnson",
                    ];
                    row()
                        .child(
                            AvatarGroup::new("team")
                                .children(
                                    team[..4].iter().map(|name| Avatar::new(*name).name(*name)),
                                )
                                .overflow(AvatarGroupOverflow::new("team-more", team.len() - 4)),
                        )
                        .child(
                            AvatarGroup::new("reviewers")
                                .size(AvatarSize::Lg)
                                .shape(AvatarShape::Rounded)
                                .child(
                                    Avatar::new("reviewer-ada")
                                        .name(team[0])
                                        .status(AvatarStatusDot::new().label("Online"))
                                        .on_click(|_, _, _| {}),
                                )
                                .children(team[1..3].iter().map(|name| {
                                    Avatar::new(SharedString::from(format!("reviewer-{name}")))
                                        .name(*name)
                                        .on_click(|_, _, _| {})
                                }))
                                .overflow(
                                    AvatarGroupOverflow::new("reviewers-more", 12)
                                        .on_click(|_, _, _| {}),
                                ),
                        )
                })
        });

        let controls = shown.has("Switch and Checkbox").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    Switch::new("notifications", "Notifications")
                        .description("Mentions and replies")
                        .label_tooltip("Sent to this device only.")
                        .checked(self.notifications)
                        .on_change(cx.listener(|this, checked, _, cx| {
                            this.notifications = *checked;
                            cx.notify();
                        })),
                )
                .child(
                    Switch::new("compact", "Compact (small)")
                        .size(ControlSize::Sm)
                        .checked(self.compact)
                        .on_change(cx.listener(|this, checked, _, cx| {
                            this.compact = *checked;
                            cx.notify();
                        })),
                )
                .child(
                    Switch::new("backups", "Back up nightly")
                        .label_position(SwitchLabelPosition::Start)
                        .label_spacing(SwitchLabelSpacing::Spread)
                        .width(px(280.0))
                        .checked(self.backups)
                        .when(!self.backups, |this| {
                            this.status(InputStatus::warning("Nothing is backed up yet."))
                        })
                        .on_change(cx.listener(|this, checked, _, cx| {
                            this.backups = *checked;
                            cx.notify();
                        })),
                )
                .child(Switch::new("saving", "Saving").checked(true).loading(true))
                .child(
                    Switch::new("locked", "Disabled")
                        .checked(true)
                        .disabled(true)
                        .disabled_message("Managed by your organization."),
                )
                .child(Divider::horizontal())
                .child(
                    Checkbox::new("both", "Both of these")
                        .checked(self.terms && self.newsletter)
                        .indeterminate(self.terms != self.newsletter)
                        .on_change(cx.listener(|this, checked, _, cx| {
                            this.terms = *checked;
                            this.newsletter = *checked;
                            cx.notify();
                        })),
                )
                .child(
                    Checkbox::new("terms", "I accept the terms")
                        .checked(self.terms)
                        .required(true)
                        .description("You can withdraw at any time.")
                        .when(!self.terms, |this| {
                            this.status(InputStatus::error("Accept the terms to continue."))
                        })
                        .width(px(280.0))
                        .on_change(cx.listener(|this, checked, _, cx| {
                            this.terms = *checked;
                            cx.notify();
                        })),
                )
                .child(
                    Checkbox::new("newsletter", "Send me the newsletter (small)")
                        .size(ControlSize::Sm)
                        .checked(self.newsletter)
                        .on_change(cx.listener(|this, checked, _, cx| {
                            this.newsletter = *checked;
                            cx.notify();
                        })),
                )
                .child(
                    Checkbox::new("syncing", "Syncing")
                        .checked(true)
                        .loading(true),
                )
                .child(
                    Checkbox::new("readonly", "Disabled")
                        .disabled(true)
                        .disabled_message("Ask an admin to turn this on."),
                )
                .child(
                    Checkbox::new("locked-check", "Disabled, checked")
                        .checked(true)
                        .disabled(true),
                )
        });

        let radios = shown.has("RadioList").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_5()
                .child(
                    RadioList::new("contact", "Contact me by")
                        .description("We only use it for your orders.")
                        .required(true)
                        .when(self.contact == "sms", |this| {
                            this.status(InputStatus::warning("Texts may cost extra."))
                        })
                        .width(px(280.0))
                        .value(self.contact.clone())
                        .item(RadioListItem::new("email", "Email").description("A daily digest"))
                        .item(RadioListItem::new("sms", "SMS"))
                        .item(RadioListItem::new("post", "Post").disabled(true))
                        .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                            this.contact = value.clone();
                            cx.notify();
                        })),
                )
                .child(
                    RadioList::new("density", "Density (small, horizontal)")
                        .size(ControlSize::Sm)
                        .orientation(Axis::Horizontal)
                        .value(self.density.clone())
                        .item(RadioListItem::new("compact", "Compact"))
                        .item(RadioListItem::new("comfortable", "Comfortable"))
                        .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                            this.density = value.clone();
                            cx.notify();
                        })),
                )
                .child(
                    RadioList::new("locked-radio", "Disabled")
                        .disabled(true)
                        .disabled_message("Ask an admin to change this.")
                        .value("on")
                        .item(RadioListItem::new("on", "Chosen"))
                        .item(RadioListItem::new("off", "Other")),
                )
        });

        const CHANNELS: [&str; 3] = ["email", "sms", "push"];
        let all_channels = CHANNELS
            .iter()
            .all(|c| self.channels.iter().any(|v| v == c));
        let some_channels = !self.channels.is_empty() && !all_channels;
        let checkbox_lists = shown.has("CheckboxList").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_5()
                .child(
                    CheckboxList::new("channels", "Notify me by")
                        .description("Pick any number of channels.")
                        .width(px(280.0))
                        .value(self.channels.clone())
                        .item(CheckboxListItem::new("email", "Email").description("A daily digest"))
                        .item(CheckboxListItem::new("sms", "SMS"))
                        .item(
                            CheckboxListItem::new("push", "Push")
                                .end_content(Badge::new("New").variant(BadgeVariant::Info)),
                        )
                        .item(CheckboxListItem::new("post", "Post").disabled(true))
                        .on_change(cx.listener(|this, values: &Vec<SharedString>, _, cx| {
                            this.channels = values.clone();
                            cx.notify();
                        })),
                )
                .child(
                    CheckboxList::new("channels-all", "Select all (compact, dividers)")
                        .density(ListDensity::Compact)
                        .dividers(true)
                        .width(px(280.0))
                        .item(
                            CheckboxListItem::new("all", "All channels")
                                .checked(all_channels)
                                .indeterminate(some_channels)
                                .on_check(cx.listener(|this, checked: &bool, _, cx| {
                                    this.channels = if *checked {
                                        CHANNELS.iter().map(|c| SharedString::from(*c)).collect()
                                    } else {
                                        Vec::new()
                                    };
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    CheckboxList::new("locked-checkboxes", "Disabled")
                        .disabled(true)
                        .disabled_message("Ask an admin to change this.")
                        .value(["on"])
                        .item(CheckboxListItem::new("on", "Chosen"))
                        .item(CheckboxListItem::new("off", "Other")),
                )
        });
        let segmented = shown.has("SegmentedControl").then(|| {
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_5()
                .w(px(320.0))
                .child(
                    SegmentedControl::new("view", "View")
                        .value(self.view.clone())
                        .item(SegmentedControlItem::new("day", "Day"))
                        .item(SegmentedControlItem::new("week", "Week"))
                        .item(SegmentedControlItem::new("month", "Month"))
                        .item(SegmentedControlItem::new("year", "Year").disabled(true))
                        .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                            this.view = value.clone();
                            cx.notify();
                        })),
                )
                .child(
                    SegmentedControl::new("range", "Range")
                        .size(ElementSize::Sm)
                        .layout(SegmentedControlLayout::Fill)
                        .w_full()
                        .value(self.range.clone())
                        .item(SegmentedControlItem::new("7d", "7 days"))
                        .item(SegmentedControlItem::new("30d", "30 days"))
                        .item(SegmentedControlItem::new("90d", "90 days"))
                        .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                            this.range = value.clone();
                            cx.notify();
                        })),
                )
                .child(
                    SegmentedControl::new("locked-segments", "Disabled")
                        .size(ElementSize::Lg)
                        .disabled(true)
                        .value("on")
                        .item(SegmentedControlItem::new("on", "On"))
                        .item(SegmentedControlItem::new("off", "Off")),
                )
        });

        let tabs = shown.has("TabList").then(|| {
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_5()
                .w(px(360.0))
                .child(
                    TabList::new("sections")
                        .divider(true)
                        .value(self.section.clone())
                        .tab(Tab::new("overview", "Overview"))
                        .tab(
                            Tab::new("activity", "Activity")
                                .end_content(Badge::new("3").variant(BadgeVariant::Info)),
                        )
                        .tab(Tab::new("settings", "Settings"))
                        .tab(Tab::new("billing", "Billing").disabled(true))
                        .menu(
                            TabMenu::new("More")
                                .option(TabMenuOption::new("members", "Members"))
                                .option(TabMenuOption::new("integrations", "Integrations"))
                                .option(TabMenuOption::new("audit", "Audit log")),
                        )
                        .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                            this.section = value.clone();
                            cx.notify();
                        })),
                )
                .child(
                    TabList::new("layouts")
                        .size(ElementSize::Sm)
                        .layout(TabListLayout::Fill)
                        .w_full()
                        .value(self.layout.clone())
                        .tab(Tab::new("grid", "Grid"))
                        .tab(Tab::new("list", "List"))
                        .tab(Tab::new("calendar", "Calendar"))
                        .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                            this.layout = value.clone();
                            cx.notify();
                        })),
                )
                .child(
                    [
                        "Overview",
                        "Activity",
                        "Members",
                        "Integrations",
                        "Security",
                        "Notifications",
                    ]
                    .into_iter()
                    .fold(
                        TabList::new("topics")
                            .divider(true)
                            .value(self.topic.clone()),
                        |list, label| list.tab(Tab::new(label.to_lowercase(), label)),
                    )
                    .on_change(cx.listener(
                        |this, value: &SharedString, _, cx| {
                            this.topic = value.clone();
                            cx.notify();
                        },
                    )),
                )
                .child(
                    Card::new().w_full().child(Heading::new(4, "Team")).child(
                        TabList::new("team-sections")
                            .divider(true)
                            .edge(TabListEdge::Outset)
                            .value(self.section.clone())
                            .tab(Tab::new("overview", "Overview"))
                            .tab(Tab::new("activity", "Activity"))
                            .tab(Tab::new("settings", "Settings"))
                            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                                this.section = value.clone();
                                cx.notify();
                            })),
                    ),
                )
        });

        let inputs = shown.has("TextInput").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_5()
                .w(px(320.0))
                .child(
                    TextInput::new("name", "Name")
                        .description("As it appears on your card.")
                        .required(true)
                        .has_clear(true)
                        .value(self.name.clone())
                        .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                            this.name = value.clone();
                            cx.notify();
                        })),
                )
                .child(
                    TextInput::new("email", "Email")
                        .optional(true)
                        .label_tooltip("Receipts and sign-in links go here.")
                        .start_icon("@")
                        .placeholder("you@example.com")
                        .status(InputStatus::error("Add the domain, like example.com."))
                        .value(self.email.clone())
                        .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                            this.email = value.clone();
                            cx.notify();
                        })),
                )
                .child(
                    TextInput::new("password", "Password (masked, small)")
                        .size(ElementSize::Sm)
                        .masked(true)
                        .status(InputStatus::new(InputStatusType::Success))
                        .value(self.password.clone())
                        .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                            this.password = value.clone();
                            cx.notify();
                        })),
                )
                .child(
                    TextInput::new("search", "Search")
                        .label_hidden(true)
                        .size(ElementSize::Lg)
                        .placeholder("Search (large, label hidden)"),
                )
                .child(
                    TextInput::new("locked-input", "Disabled")
                        .disabled(true)
                        .disabled_message("Only an admin can change this.")
                        .value("Can't touch this"),
                )
        });

        let forms = shown.has("FormLayout").then(|| {
            row()
                .items_start()
                .child(
                    div().w(px(400.0)).child(
                        FormLayout::new("form-labels")
                            .direction(FormLayoutDirection::HorizontalLabels)
                            .default_optionality(FormOptionality::Required)
                            .child(TextInput::new("form-name", "Name").value("Ada Lovelace"))
                            .child(
                                TextInput::new("form-handle", "Display name")
                                    .description("Shown on your profile")
                                    .optional(true),
                            )
                            .child(TextArea::new("form-bio", "Bio").value("Mathematician.")),
                    ),
                )
                .child(
                    div().w(px(360.0)).child(
                        FormLayout::new("form-stack")
                            .child(
                                FormLayout::new("form-row")
                                    .direction(FormLayoutDirection::Horizontal)
                                    .child(TextInput::new("form-city", "City").value("London"))
                                    .child(TextInput::new("form-postcode", "Postcode")),
                            )
                            .child(TextInput::new("form-street", "Street").required(true)),
                    ),
                )
        });

        let typeaheads = shown.has("Typeahead").then(|| {
            let people = [
                ("ada", "Ada Lovelace", "Pilot"),
                ("alan", "Alan Turing", "Signals"),
                ("grace", "Grace Hopper", "Harbor master"),
                ("katherine", "Katherine Johnson", "Navigator"),
            ];
            let role = move |id: &str| people.iter().find(|(name, ..)| *name == id).map(|p| p.2);
            let berths = [
                (
                    "North harbor",
                    ["N1 Fuel dock", "N2 Long pier", "N3 Slipway"],
                ),
                (
                    "South harbor",
                    ["S1 Ferry stage", "S2 Fish market", "S3 Marina"],
                ),
            ];
            div()
                .flex()
                .flex_col()
                .gap_5()
                .w(px(320.0))
                .child(
                    Typeahead::new(
                        "on-watch",
                        "On watch",
                        people
                            .map(|(id, name, role)| SearchableItem::new(id, name).keywords([role])),
                    )
                    .description("Search by name or role.")
                    .value(self.on_watch.clone())
                    .on_change(cx.listener(|this, person: &Option<_>, _, cx| {
                        this.on_watch.clone_from(person);
                        cx.notify();
                    }))
                    .render_item(move |person, _, _| {
                        let avatar = Avatar::new(format!("on-watch-{}", person.id()))
                            .name(person.label().clone())
                            .size(AvatarSize::Sm);
                        let item = TypeaheadItem::new(person).icon(avatar);
                        match role(person.id()) {
                            Some(role) => item.description(role),
                            None => item,
                        }
                    }),
                )
                .child(
                    Typeahead::new(
                        "berth",
                        "Berth",
                        berths.into_iter().flat_map(|(harbor, names)| {
                            names.map(|name| SearchableItem::new(name, name).group(harbor))
                        }),
                    )
                    .placeholder("Pick or search a berth")
                    .has_entries_on_focus(true)
                    .value(self.berth.clone())
                    .on_change(cx.listener(|this, berth: &Option<_>, _, cx| {
                        this.berth.clone_from(berth);
                        cx.notify();
                    }))
                    .when(self.berth.is_none(), |field| {
                        field.status(InputStatus::warning("The ship has no berth yet."))
                    }),
                )
                .child(
                    Typeahead::new(
                        "home-port",
                        "Home port",
                        [SearchableItem::new("oslo", "Oslo")],
                    )
                    .size(ElementSize::Sm)
                    .value(SearchableItem::new("oslo", "Oslo"))
                    .disabled(true)
                    .disabled_message("Set by the ship's papers"),
                )
        });
        let power_searches = shown.has("PowerSearch").then(|| {
            let found: Vec<_> = VOYAGES
                .iter()
                .filter(|voyage| self.voyages.iter().all(|filter| voyage.matches(filter)))
                .collect();
            let crew = PowerSearchInput::Integer(PowerSearchNumbers {
                min: Some(0.0),
                units: Some("people".into()),
                ..Default::default()
            });
            let config = PowerSearchConfig::new([
                PowerSearchField::new(
                    "ship",
                    "Ship",
                    [
                        PowerSearchOperator::new(
                            "contains",
                            "contains",
                            PowerSearchInput::string(),
                        ),
                        PowerSearchOperator::new("is", "is", PowerSearchInput::string()),
                    ],
                ),
                PowerSearchField::options(
                    "status",
                    "Status",
                    [("port", "In port"), ("sea", "At sea"), ("late", "Late")],
                )
                .value_only_match(["is"]),
                PowerSearchField::new(
                    "crew",
                    "Crew",
                    [
                        PowerSearchOperator::new("over", "is more than", crew.clone()),
                        PowerSearchOperator::new("under", "is less than", crew),
                    ],
                ),
                PowerSearchField::boolean("cargo", "Carries cargo"),
            ])
            .content_search_field("ship");
            div()
                .flex()
                .flex_col()
                .gap_4()
                .w(px(560.0))
                .max_w_full()
                .child(
                    PowerSearch::new("voyages", config)
                        .label("Search voyages")
                        .placeholder("Ship, status, crew…")
                        .start_icon_named("search")
                        .filters(self.voyages.clone())
                        .result_count(found.len())
                        .on_change(cx.listener(|this, change: &PowerSearchChange, _, cx| {
                            this.voyages.clone_from(&change.filters);
                            cx.notify();
                        })),
                )
                .child(
                    List::new("voyages-found").items(found.into_iter().map(|voyage| {
                        let status = match voyage.status {
                            "port" => "in port",
                            "sea" => "at sea",
                            _ => "late",
                        };
                        let cargo = if voyage.has_cargo { ", cargo" } else { "" };
                        ListItem::new(voyage.ship, voyage.ship)
                            .description(format!("{} people, {status}{cargo}", voyage.crew))
                    })),
                )
        });
        let tokenizers = shown.has("Tokenizer").then(|| {
            let people = [
                ("ada", "Ada Lovelace"),
                ("alan", "Alan Turing"),
                ("barbara", "Barbara Liskov"),
                ("grace", "Grace Hopper"),
                ("katherine", "Katherine Johnson"),
            ]
            .map(|(id, name)| SearchableItem::new(id, name));
            let boards = |field: Tokenizer, cx: &mut Context<'_, Self>| {
                field.value(self.boarding.clone()).on_change(cx.listener(
                    |this, change: &TokenizerChange, _, cx| {
                        this.boarding.clone_from(&change.items);
                        cx.notify();
                    },
                ))
            };
            let boarding = Tokenizer::new("boarding", "Boarding", people.clone())
                .description("Backspace takes the last one off.")
                .has_entries_on_focus(true)
                .has_clear(true);
            let one_line = Tokenizer::new("boarding-line", "On one line", people.clone())
                .token_overflow_behavior(TokenizerOverflowBehavior::UnfocusedInline);
            let grouped = Tokenizer::new("boarding-group", "Passengers", people);
            div()
                .flex()
                .flex_col()
                .gap_5()
                .w(px(320.0))
                .child(boards(boarding, cx))
                .child(boards(one_line, cx))
                .child(
                    Tokenizer::new(
                        "cargo",
                        "Cargo labels",
                        ["Fragile", "Keep dry", "Refrigerated"]
                            .map(|label| SearchableItem::new(label, label)),
                    )
                    .description("Type one of your own to create it.")
                    .has_create(true)
                    .max_entries(3)
                    .end_content(
                        Text::new(format!("{} of 3", self.cargo.len())).role(TextRole::Supporting),
                    )
                    .value(self.cargo.clone())
                    .on_change(cx.listener(
                        |this, change: &TokenizerChange, _, cx| {
                            this.cargo.clone_from(&change.items);
                            cx.notify();
                        },
                    )),
                )
                .child(
                    InputGroup::new("boarding-row", "In a group")
                        .child(boards(grouped, cx))
                        .child(Button::new("boarding-send", "Notify")),
                )
        });
        let voyage_columns = || {
            [
                TransferListOption::new("ship", "Ship")
                    .transfer_disabled(true)
                    .disabled_message("Always shown"),
                TransferListOption::new("status", "Status"),
                TransferListOption::new("captain", "Captain").group("People"),
                TransferListOption::new("crew", "Crew").group("People"),
                TransferListOption::new("passengers", "Passengers").group("People"),
                TransferListOption::new("departs", "Departs").group("Dates"),
                TransferListOption::new("arrives", "Arrives").group("Dates"),
            ]
        };
        let transfer_list_selectors = shown.has("TransferListSelector").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    TransferListSelector::new("columns-staged", "Voyage columns")
                        .description("Shown once you apply them.")
                        .options(voyage_columns())
                        .value(self.columns.clone())
                        .commit_behavior(TransferListCommitBehavior::Staged)
                        .width(px(320.0))
                        .has_search(true)
                        .has_select_all(true)
                        .has_clear(true)
                        // A staged move comes with the other changes.
                        .reorderable(
                            Reorderable::new(|_, _, _| {}).is_reorderable(|key| key != "ship"),
                        )
                        .on_change(cx.listener(|this, columns: &[SharedString], _, cx| {
                            this.columns = columns.to_vec();
                            cx.notify();
                        })),
                )
                .child(
                    TransferListSelector::new("columns-wide", "Printed columns")
                        .options(voyage_columns())
                        .value(self.columns.clone())
                        .on_change(cx.listener(|this, columns: &[SharedString], _, cx| {
                            this.columns = columns.to_vec();
                            cx.notify();
                        })),
                )
        });
        let transfer_lists = shown.has("TransferList").then(|| {
            let reorderable = Reorderable::new(cx.listener(|this, step: &ReorderMove, _, cx| {
                let columns = &mut this.columns;
                if let Some(at) = columns.iter().position(|column| *column == step.key) {
                    let column = columns.remove(at);
                    columns.insert(step.to, column);
                    cx.notify();
                }
            }))
            .is_reorderable(|key| key != "ship");
            div().w(px(680.0)).max_w_full().child(
                TransferList::new("voyage-columns", "Voyage columns")
                    .description("Choose the columns to show, and their order.")
                    .options(voyage_columns())
                    .value(self.columns.clone())
                    .has_search(true)
                    .has_select_all(true)
                    .has_clear(true)
                    .reorderable(reorderable)
                    .on_change(cx.listener(|this, columns: &[SharedString], _, cx| {
                        this.columns = columns.to_vec();
                        cx.notify();
                    })),
            )
        });
        let complex_selectors = shown.has("ComplexSelector").then(|| {
            let this = cx.entity().downgrade();
            let mooring = self.mooring.clone();
            let berths = move |close: Rc<dyn Fn(&mut Window, &mut App)>| {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(["North", "South"].map(|quay| {
                        row()
                            .child(div().w(px(56.0)).child(Text::new(quay)))
                            .children((1..=4).map(|number| {
                                let name = SharedString::from(format!("{quay} {number}"));
                                let (this, close) = (this.clone(), close.clone());
                                Button::new(name.clone(), name.clone())
                                    .size(ElementSize::Sm)
                                    .variant(if name == mooring {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Secondary
                                    })
                                    .on_click(move |_, window, cx| {
                                        let _ = this.update(cx, |this, cx| {
                                            this.mooring = name.clone();
                                            cx.notify();
                                        });
                                        close(window, cx);
                                    })
                            }))
                    }))
            };
            div()
                .flex()
                .flex_col()
                .gap_4()
                .w(px(320.0))
                .child(
                    ComplexSelector::new("berth", "Berth")
                        .description("Where the ship ties up tonight.")
                        .trigger_label(self.mooring.clone())
                        .content({
                            let berths = berths.clone();
                            move |close, _, _| berths(close)
                        }),
                )
                .child(
                    row()
                        .child(
                            ComplexSelector::new("berth-secondary", "Berth")
                                .label_hidden(true)
                                .variant(SelectorVariant::Secondary)
                                .trigger_label(self.mooring.clone())
                                .width(px(160.0))
                                .content({
                                    let berths = berths.clone();
                                    move |close, _, _| berths(close)
                                }),
                        )
                        .child(
                            ComplexSelector::new("berth-ghost", "Berth")
                                .label_hidden(true)
                                .variant(SelectorVariant::Ghost)
                                .trigger_label(self.mooring.clone())
                                .content(move |close, _, _| berths(close)),
                        ),
                )
                .child(
                    ComplexSelector::new("berth-disabled", "Winter berth")
                        .disabled(true)
                        .disabled_message("The harbor master assigns it"),
                )
        });
        let file_inputs = shown.has("FileInput").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_5()
                .w(px(320.0))
                .child(
                    FileInput::new("license", "Captain's license")
                        .description("A PDF or a picture, up to 5 MB.")
                        .accept(".pdf,image/*")
                        .max_size(5 * 1024 * 1024)
                        .value(self.license.clone())
                        .on_change(cx.listener(|this, files: &[PathBuf], _, cx| {
                            this.license = files.to_vec();
                            cx.notify();
                        })),
                )
                .child(
                    FileInput::new("logs", "Ship's logs")
                        .description("Up to three text files.")
                        .mode(FileInputMode::Dropzone)
                        .placeholder("Drop files here, or press to choose")
                        .multiple(true)
                        .accept("text/*,.log")
                        .max_files(3)
                        .value(self.logs.clone())
                        .on_change(cx.listener(|this, files: &[PathBuf], _, cx| {
                            this.logs = files.to_vec();
                            cx.notify();
                        })),
                )
                .child(
                    FileInput::new("manifest", "Cargo manifest")
                        .value(["manifest-q3.csv"])
                        .loading(true),
                )
                .child(
                    FileInput::new("permit", "Harbor permit")
                        .required(true)
                        .status(InputStatus::error("Add the permit to dock")),
                )
        });
        let input_groups = shown.has("InputGroup").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_5()
                .w(px(320.0))
                .child(
                    InputGroup::new("price-group", "Price")
                        .description("Before tax")
                        .child(InputGroupText::new("$"))
                        .child(TextInput::new("price", "Amount").value("42"))
                        .child(InputGroupText::new("USD")),
                )
                .child(
                    InputGroup::new("search-group", "Search")
                        .label_hidden(true)
                        .size(ElementSize::Sm)
                        .child(
                            TextInput::new("search-docs", "Query")
                                .placeholder("Search docs (small)"),
                        )
                        .child(Button::new("search-go", "Go")),
                )
                .child(
                    InputGroup::new("seats-group", "Seats")
                        .status(InputStatus::warning("More seats than your plan has"))
                        .child(NumberInput::new("seats-count", "Seats").value(12.0))
                        .child(InputGroupText::new("seats")),
                )
                .child(
                    InputGroup::new("invite-group", "Invite link")
                        .disabled(true)
                        .child(Button::new("invite-copy", "Copy"))
                        .child(TextInput::new("invite-link", "Link").value("example.com/i/42")),
                )
        });

        let scrollable_areas =
            shown.has("ScrollableArea").then(|| {
                div()
                    .flex()
                    .gap_5()
                    .child(
                        ScrollableArea::new("scroll-activity", "Activity")
                            .width(px(240.0))
                            .height(px(120.0))
                            .padding(SpacingStep::S3)
                            .children((1..=10).map(|i| {
                                Text::new(format!("Entry {i}: deployed build {}", 100 + i))
                            })),
                    )
                    .child(
                        ScrollableArea::new("scroll-log", "Log")
                            .axis(ScrollAxis::Both)
                            .width(px(240.0))
                            .height(px(120.0))
                            .padding(SpacingStep::S3)
                            .children((1..=8).map(|i| {
                                Text::new(format!(
                                    "{i:02} GET /api/builds/{} 200 in {}ms from the deploy runner",
                                    100 + i,
                                    12 * i
                                ))
                            })),
                    )
            });

        let metadata_lists = shown.has("MetadataList").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_5()
                .child(
                    MetadataList::new("meta-single")
                        .max_items(3)
                        .item(MetadataListItem::new("Status").child("Active"))
                        .item(MetadataListItem::new("Owner").child("Design systems"))
                        .item(MetadataListItem::new("Created").child("March 3, 2025"))
                        .item(MetadataListItem::new("Region").child("us-east-1")),
                )
                .child(
                    MetadataList::new("meta-columns")
                        .columns(MetadataListColumns::Count(2))
                        .item(MetadataListItem::new("Plan").child("Enterprise"))
                        .item(MetadataListItem::new("Seats").child("48 of 50"))
                        .item(MetadataListItem::new("Renews").child("June 1, 2026"))
                        .item(MetadataListItem::new("Billing").child("Annual")),
                )
                .child(
                    MetadataList::new("meta-horizontal")
                        .orientation(Axis::Horizontal)
                        .item(MetadataListItem::new("Build").child("#4821"))
                        .item(MetadataListItem::new("Branch").child("main"))
                        .item(MetadataListItem::new("Duration").child("3m 12s")),
                )
        });
        let numbers = shown.has("NumberInput").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_5()
                .w(px(320.0))
                .child(
                    NumberInput::new("seats", "Seats")
                        .description("Whole seats, 1 to 12; Up and Down step.")
                        .min(1.0)
                        .max(12.0)
                        .integer_only(true)
                        .has_number_steppers(true)
                        .value(self.seats)
                        .on_change(cx.listener(|this, value: &Option<f64>, _, cx| {
                            this.seats = *value;
                            cx.notify();
                        })),
                )
                .child(
                    NumberInput::new("budget", "Budget")
                        .optional(true)
                        .has_clear(true)
                        .step(50.0)
                        .units("USD")
                        .placeholder("0")
                        .format_value(|v| format!("{v:.2}").into())
                        .value(self.budget)
                        .on_change(cx.listener(|this, value: &Option<f64>, _, cx| {
                            this.budget = *value;
                            cx.notify();
                        })),
                )
                .child(
                    NumberInput::new("opacity", "Opacity (small, warning)")
                        .size(ElementSize::Sm)
                        .min(0.0)
                        .max(100.0)
                        .units("%")
                        .status(InputStatus::warning("Below 20% is hard to see."))
                        .value(Some(15.0)),
                )
                .child(
                    NumberInput::new("locked-number", "Disabled")
                        .disabled(true)
                        .has_number_steppers(true)
                        .disabled_message("Set by the plan.")
                        .value(Some(40.0)),
                )
        });

        let pagination = shown.has("Pagination").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_5()
                .child(
                    Pagination::new("results-pages", self.results_page)
                        .total_items(240)
                        .page_size(self.results_page_size)
                        .page_size_options([10, 25, 50])
                        .on_page_size_change(cx.listener(|this, size: &usize, _, cx| {
                            this.results_page_size = *size;
                            cx.notify();
                        }))
                        .on_change(cx.listener(|this, page: &usize, _, cx| {
                            this.results_page = *page;
                            cx.notify();
                        })),
                )
                .child(
                    Pagination::new("results-count", self.results_page)
                        .variant(PaginationVariant::Count)
                        .total_items(240)
                        .page_size(self.results_page_size)
                        .on_change(cx.listener(|this, page: &usize, _, cx| {
                            this.results_page = *page;
                            cx.notify();
                        })),
                )
                .child(
                    Pagination::new("results-input", self.results_page)
                        .variant(PaginationVariant::Input)
                        .total_items(240)
                        .page_size(self.results_page_size)
                        .size(PaginationSize::Sm)
                        .on_change(cx.listener(|this, page: &usize, _, cx| {
                            this.results_page = *page;
                            cx.notify();
                        })),
                )
                .child(
                    Pagination::new("slides", self.slide)
                        .variant(PaginationVariant::Dots)
                        .total_pages(6)
                        .on_change(cx.listener(|this, page: &usize, _, cx| {
                            this.slide = *page;
                            cx.notify();
                        })),
                )
                .child(
                    Pagination::new("feed", self.feed_page)
                        .variant(PaginationVariant::Compact)
                        .has_more(self.feed_page < 4)
                        .on_change(cx.listener(|this, page: &usize, _, cx| {
                            this.feed_page = *page;
                            cx.notify();
                        })),
                )
                .child(
                    Pagination::new("locked-pages", 3)
                        .total_pages(8)
                        .disabled(true),
                )
        });

        let areas = shown.has("TextArea").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_5()
                .w(px(320.0))
                .child(
                    TextArea::new("bio", "Bio")
                        .description("A few lines about you.")
                        .max_length(120)
                        .value(self.bio.clone())
                        .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                            this.bio = value.clone();
                            cx.notify();
                        })),
                )
                .child(
                    TextArea::new("note", "Note (small, over its limit)")
                        .size(ElementSize::Sm)
                        .rows(2)
                        .max_length(40)
                        .status(InputStatus::warning("Keep it under 40 characters."))
                        .value(self.note.clone())
                        .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                            this.note = value.clone();
                            cx.notify();
                        })),
                )
                .child(
                    TextArea::new("feedback", "Feedback")
                        .optional(true)
                        .loading(true)
                        .size(ElementSize::Lg)
                        .placeholder("Tell us anything (large)"),
                )
                .child(
                    TextArea::new("locked-area", "Disabled")
                        .disabled(true)
                        .rows(1)
                        .value("Read me, don't edit me"),
                )
        });

        let progress = shown.has("ProgressBar").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_5()
                .w(px(320.0))
                .child(
                    ProgressBar::new("upload", "Uploading")
                        .value(64.0)
                        .value_label(true)
                        .mark(50.0, "Halfway")
                        .mark(80.0, "Goal"),
                )
                .child(
                    ProgressBar::new("disk", "Disk usage")
                        .value(3.2)
                        .max(5.0)
                        .value_label(true)
                        .format_value_label(|value, max| {
                            format!("{value:.1} of {max:.0} GB").into()
                        })
                        .variant(ProgressBarVariant::Warning),
                )
                .child(
                    ProgressBar::new("tests", "Tests")
                        .value(100.0)
                        .variant(ProgressBarVariant::Success),
                )
                .child(ProgressBar::new("sync", "Syncing").indeterminate(true))
                .child(
                    ProgressBar::new("canceled", "Canceled")
                        .value(30.0)
                        .value_label(true)
                        .disabled(true),
                )
        });
        let timers = shown.has("Timer").then(|| {
            div()
                .flex()
                .items_baseline()
                .gap_6()
                .child(Timer::new("timer-elapsed"))
                .child(Timer::new("timer-clock").format(TimerFormat::Clock))
                .child(
                    Timer::new("timer-build")
                        .start_time(self.build_started)
                        .role(TextRole::Body)
                        .size(TextSize::Lg)
                        .color(TextColor::Primary)
                        .weight(TextWeight::Semibold),
                )
        });
        let hours = |n: u64| std::time::Duration::from_secs(n * 3600);
        // 2025-03-21T20:11:53Z.
        let released = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_742_587_913);
        let timestamps = shown.has("Timestamp").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    row()
                        .items_baseline()
                        .child(
                            Timestamp::new("ts-relative", self.build_started - hours(2)).live(true),
                        )
                        .child(
                            Timestamp::new("ts-short", self.build_started - hours(3))
                                .format(TimestampFormat::RelativeShort),
                        )
                        .child(
                            Timestamp::new("ts-future", self.build_started + hours(50))
                                .format(TimestampFormat::Relative),
                        ),
                )
                .child(
                    row()
                        .items_baseline()
                        .child(
                            Timestamp::new("ts-date", released).format(TimestampFormat::DateLong),
                        )
                        .child(
                            Timestamp::new("ts-zone", released)
                                .format(TimestampFormat::DateTime)
                                .time_zone("America/New_York")
                                .timezone_shown(true),
                        )
                        .child(
                            Timestamp::new("ts-system", released)
                                .format(TimestampFormat::SystemDateTime)
                                .time_zone("UTC")
                                .role(TextRole::Code),
                        ),
                )
                .child(
                    row()
                        .items_baseline()
                        .child(
                            Timestamp::new("ts-entries", released)
                                .format(TimestampFormat::Date)
                                .tooltip_entries([
                                    TimestampTooltipEntry::new().label("Your time"),
                                    TimestampTooltipEntry::new().time_zone("UTC").label("UTC"),
                                    TimestampTooltipEntry::new()
                                        .time_zone("UTC")
                                        .format(TimestampTooltipFormat::SystemDateTime)
                                        .label("ISO")
                                        .copyable(true),
                                ]),
                        )
                        .child(
                            Timestamp::new("ts-link", self.build_started - hours(26))
                                .href("https://github.com/maelttt/gpui-asterism")
                                .role(TextRole::Body)
                                .color(TextColor::Primary),
                        ),
                )
        });
        let spinners = shown.has("Spinner").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    row()
                        .items_center()
                        .child(Spinner::new("spin-sm").size(SpinnerSize::Sm))
                        .child(Spinner::new("spin-md"))
                        .child(Spinner::new("spin-lg").size(SpinnerSize::Lg))
                        .child(Spinner::new("spin-xl").size(SpinnerSize::Xl))
                        .child(Spinner::new("spin-subtle").shade(SpinnerShade::Subtle))
                        // Black, standing in for the photo or video an `onMedia`
                        // spinner sits on, in every mode.
                        .child(
                            div()
                                .flex()
                                .p(px(t.space.s2))
                                .rounded(px(t.radius.element))
                                .bg(t.color.on_light.hsla())
                                .child(Spinner::new("spin-media").shade(SpinnerShade::OnMedia)),
                        ),
                )
                .child(
                    Spinner::new("spin-label")
                        .size(SpinnerSize::Lg)
                        .label("Loading results"),
                )
        });
        let banners = shown.has("Banner").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .when(!self.welcome_dismissed, |this| {
                    this.child(
                        Banner::new("welcome", BannerStatus::Info, "Welcome back")
                            .dismissable(true)
                            .on_dismiss(cx.listener(|this, _, _, cx| {
                                this.welcome_dismissed = true;
                                cx.notify();
                            })),
                    )
                })
                .child(
                    Banner::new("storage", BannerStatus::Warning, "Storage almost full")
                        .description("You have used 90% of your storage.")
                        .end_content(
                            Button::new("upgrade", "Upgrade")
                                .variant(ButtonVariant::Ghost)
                                .size(ElementSize::Sm),
                        ),
                )
                .child(
                    Banner::new("errors", BannerStatus::Error, "Multiple errors found")
                        .description("Fix these issues to continue.")
                        .open(self.details_open)
                        .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                            this.details_open = *open;
                            cx.notify();
                        }))
                        .child(Text::new("The email address is invalid."))
                        .child(Text::new("The password is too short.")),
                )
                .child(
                    Banner::new("deployed", BannerStatus::Success, "Deployed")
                        .container(BannerContainer::Section)
                        .elevation(Elevation::Med),
                )
        });

        let chat =
            shown.has("ChatMessageList").then(|| {
                let navi = |id: &'static str| Avatar::new(id).name("Navi");
                Card::new().w(px(560.0)).max_w_full().padding(SpacingStep::S0).child(
                ChatMessageList::new("chat")
                    .child(
                        ChatSystemMessage::new("Today").variant(ChatSystemMessageVariant::Divider),
                    )
                    .child(
                        ChatMessage::new("chat-question", ChatMessageSender::User)
                            .child(
                                ChatMessageBubble::new()
                                    .group(ChatBubbleGroup::First)
                                    .child("The nightly build failed again."),
                            )
                            .child(
                                ChatMessageBubble::new()
                                    .group(ChatBubbleGroup::Last)
                                    .metadata(
                                        ChatMessageMetadata::new("chat-question-meta")
                                            .timestamp("2:30 PM")
                                            .status(ChatMessageStatus::Read),
                                    )
                                    .child("Can you find out why?"),
                            ),
                    )
                    .child(
                        ChatMessage::new("chat-answer", ChatMessageSender::Assistant)
                            .avatar(navi("chat-navi"))
                            .name("Navi")
                            .child(ChatToolCalls::new(
                                "chat-calls",
                                [
                                    ChatToolCall::new("read_log")
                                        .target("nightly.log")
                                        .duration("120ms")
                                        .result_detail(CodeBlock::new(
                                            "chat-log",
                                            "sync::retries_after_a_drop\n  timed out after 30s",
                                        )),
                                    ChatToolCall::new("run_tests")
                                        .target("cargo test sync")
                                        .node("navi")
                                        .status(ChatToolCallStatus::Error)
                                        .error_message("Exit code 101"),
                                    ChatToolCall::new("edit")
                                        .target("retry.rs")
                                        .additions(12)
                                        .deletions(3)
                                        .duration("1.2s"),
                                ],
                            ))
                            .child(
                                ChatMessageBubble::new()
                                    .metadata(
                                        ChatMessageMetadata::new("chat-answer-meta")
                                            .timestamp("2:31 PM")
                                            .footer("12 sources"),
                                    )
                                    .child(Markdown::new(
                                        "chat-answer-text",
                                        "One test timed out: `sync::retries_after_a_drop`. \
                                         It waits on **the real network**, so it fails when \
                                         the runner is slow.\n\n\
                                         1. Give it a fake clock\n\
                                         2. Raise the limit until then",
                                    )),
                            ),
                    )
                    .child(ChatSystemMessage::new("Grace joined the conversation"))
                    .child(
                        ChatMessage::new("chat-reply", ChatMessageSender::User).child(
                            ChatMessageBubble::new()
                                .metadata(
                                    ChatMessageMetadata::new("chat-reply-meta")
                                        .status(ChatMessageStatus::Sending),
                                )
                                .child(
                                    ChatTokenizedText::new(
                                        "chat-reply-text",
                                        "Let us do both. @grace can review.",
                                    )
                                    .tokens([ChatComposerToken::new("@grace", "Grace Hopper")
                                        .variant(BadgeVariant::Blue)]),
                                ),
                        ),
                    ),
            )
            });

        let composer = shown.has("ChatComposer").then(|| {
            let people = [
                SearchableItem::new("ada", "Ada Lovelace"),
                SearchableItem::new("alan", "Alan Turing"),
                SearchableItem::new("grace", "Grace Hopper"),
            ];
            let commands = [
                SearchableItem::new("explain", "Explain a failure"),
                SearchableItem::new("review", "Review a change"),
                SearchableItem::new("test", "Run the tests"),
            ];
            VStack::new()
                .gap(SpacingStep::S3)
                .w(px(480.0))
                .max_w_full()
                .child(
                    ChatComposer::new("composer")
                        .placeholder("Ask Navi, @ a person or / a command")
                        .stop_shown(self.composer_answering)
                        .when(!self.composer_files.is_empty(), |this| {
                            this.drawer(
                                ChatComposerDrawer::new("composer-files")
                                    .count(self.composer_files.len())
                                    .label("Files")
                                    .children(self.composer_files.iter().map(|&file| {
                                        Token::new(file, file).on_remove(cx.listener(
                                            move |this, _, _, cx| {
                                                this.composer_files.retain(|f| *f != file);
                                                cx.notify();
                                            },
                                        ))
                                    })),
                            )
                        })
                        .input(
                            ChatComposerInput::new("composer-input")
                                .trigger(ChatComposerTrigger::new('@', people, |person| {
                                    ChatComposerToken::new(
                                        format!("@{}", person.id()),
                                        person.label().clone(),
                                    )
                                    .variant(BadgeVariant::Blue)
                                }))
                                .trigger(ChatComposerTrigger::new('/', commands, |command| {
                                    format!("/{} ", command.id())
                                })),
                        )
                        .footer_action(
                            Button::new("composer-attach", "Attach")
                                .variant(ButtonVariant::Ghost)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.composer_files = COMPOSER_FILES.to_vec();
                                    cx.notify();
                                })),
                        )
                        .on_submit(cx.listener(|this, message: &SharedString, _, cx| {
                            this.composer_sent = message.clone();
                            this.composer_answering = true;
                            cx.notify();
                        }))
                        .on_stop(cx.listener(|this, (), _, cx| {
                            this.composer_answering = false;
                            cx.notify();
                        })),
                )
                .when(!self.composer_sent.is_empty(), |this| {
                    this.child(
                        Text::new(format!("Sent: {}", self.composer_sent))
                            .role(TextRole::Supporting),
                    )
                })
                .child(
                    ChatComposer::new("composer-offline")
                        .density(ChatDensity::Compact)
                        .elevation(Elevation::None)
                        .placeholder("Reply to Grace")
                        .status(
                            ChatComposerStatus::Warning,
                            "You are offline. Messages go out once you are back.",
                        ),
                )
        });

        let chat_layout = shown.has("ChatLayout").then(|| {
            Card::new()
                .w(px(480.0))
                .max_w_full()
                .h(px(420.0))
                .padding(SpacingStep::S0)
                .child(
                    ChatLayout::new(
                        "chat-layout",
                        ChatComposer::new("chat-layout-composer")
                            .placeholder("Ask Navi")
                            .stop_shown(self.conversation_answer.is_some())
                            .on_submit(cx.listener(|this, message: &SharedString, _, cx| {
                                this.conversation
                                    .push((ChatMessageSender::User, message.clone()));
                                this.conversation_answer = Some(cx.spawn(async |this, cx| {
                                    cx.background_executor()
                                        .timer(Duration::from_millis(1500))
                                        .await;
                                    let _ = this.update(cx, |this, cx| {
                                        this.conversation.push((
                                            ChatMessageSender::Assistant,
                                            CONVERSATION_ANSWER.into(),
                                        ));
                                        this.conversation_answer = None;
                                        cx.notify();
                                    });
                                }));
                                cx.notify();
                            }))
                            .on_stop(cx.listener(|this, (), _, cx| {
                                this.conversation_answer = None;
                                cx.notify();
                            })),
                    )
                    .child(
                        ChatMessageList::new("chat-layout-messages").children(
                            self.conversation
                                .iter()
                                .enumerate()
                                .map(|(ix, (sender, text))| {
                                    ChatMessage::new(("chat-layout-message", ix), *sender)
                                        .child(ChatMessageBubble::new().child(text.clone()))
                                }),
                        ),
                    ),
                )
        });

        let comment_pins = shown.has("CommentPin").then(|| {
            let ada = CommentUser::new("ada", "Ada Lovelace");
            let grace = CommentUser::new("grace", "Grace Hopper");
            let alan = CommentUser::new("alan", "Alan Turing");
            let lin = CommentUser::new("lin", "Lin Chen");
            row()
                .child(
                    CommentPin::new("pin-ada", "Open comment from Ada", [ada.clone()])
                        .highlighted(self.pin_open)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.pin_open = !this.pin_open;
                            cx.notify();
                        })),
                )
                .child(
                    CommentPin::new(
                        "pin-grace",
                        "Open comment from Grace, unread",
                        [grace.clone()],
                    )
                    .size(ElementSize::Md)
                    .unread_count(1),
                )
                .child(
                    CommentPin::new(
                        "pin-group",
                        "Open 3 comments from Ada and Grace",
                        [ada.clone(), grace.clone()],
                    )
                    .thread_count(3),
                )
                .child(
                    CommentPin::new(
                        "pin-crowd",
                        "Open 12 comments, 2 unread",
                        [ada.clone(), grace, alan, lin],
                    )
                    .size(ElementSize::Lg)
                    .thread_count(12)
                    .unread_count(2),
                )
                .child(
                    CommentPin::new("pin-resolved", "Resolved comment from Ada", [ada])
                        .disabled(true),
                )
        });

        let toasts = shown.has("Toast").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .when(self.archived_toast, |this| {
                    this.child(
                        Toast::new("toast-archived", "Conversation archived")
                            .auto_hide(false)
                            .end_content(
                                Button::new("toast-archived-undo", "Undo")
                                    .variant(ButtonVariant::Secondary)
                                    .size(ElementSize::Sm)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.archived_toast = false;
                                        cx.notify();
                                    })),
                            )
                            .on_dismiss(cx.listener(|this, _: &ToastDismissReason, _, cx| {
                                this.archived_toast = false;
                                cx.notify();
                            })),
                    )
                })
                .when(self.error_toast, |this| {
                    this.child(
                        Toast::new("toast-error", "Couldn't send the message")
                            .kind(ToastType::Error)
                            .on_dismiss(cx.listener(|this, _: &ToastDismissReason, _, cx| {
                                this.error_toast = false;
                                cx.notify();
                            })),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("toast-show", "Show a toast").on_click(|_, _, cx| {
                                // The Undo button dismisses the toast it sits in,
                                // whose handle exists only once it is shown.
                                let handle =
                                    std::rc::Rc::new(std::cell::Cell::new(None::<ToastHandle>));
                                let undo = handle.clone();
                                let shown = show_toast(
                                    ToastOptions::new("Draft deleted").end_content(move |_, _| {
                                        let undo = undo.clone();
                                        Button::new("toast-show-undo", "Undo")
                                            .variant(ButtonVariant::Secondary)
                                            .size(ElementSize::Sm)
                                            .on_click(move |_, _, cx| {
                                                if let Some(handle) = undo.get() {
                                                    handle.dismiss(cx);
                                                }
                                            })
                                            .into_any_element()
                                    }),
                                    cx,
                                );
                                handle.set(Some(shown));
                            }),
                        )
                        .child(
                            Button::new("toast-show-error", "Show an error")
                                .variant(ButtonVariant::Secondary)
                                .on_click(|_, _, cx| {
                                    show_toast(
                                        ToastOptions::new("Upload failed for two files")
                                            .kind(ToastType::Error),
                                        cx,
                                    );
                                }),
                        )
                        .when(!self.archived_toast || !self.error_toast, |this| {
                            this.child(
                                Button::new("toast-reset", "Show the cards again")
                                    .variant(ButtonVariant::Ghost)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.archived_toast = true;
                                        this.error_toast = true;
                                        cx.notify();
                                    })),
                            )
                        }),
                )
        });

        let selected_list = self.list_selected.clone();
        let nav_item = |id: &'static str, label: &'static str| {
            ListItem::new(id, label)
                .selected(selected_list == id)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.list_selected = id.into();
                    cx.notify();
                }))
        };
        let lists = shown.has("List").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    List::new("list-nav").items([
                        nav_item("inbox", "Inbox")
                            .end_content(Badge::new("12").variant(BadgeVariant::Info)),
                        nav_item("drafts", "Drafts"),
                        nav_item("archive", "Archive").description("Older than 30 days"),
                        ListItem::new("trash", "Trash")
                            .disabled(true)
                            .end_content(Badge::new("Soon")),
                    ]),
                )
                .child(
                    List::new("list-shortcuts")
                        .dividers(true)
                        .density(ListDensity::Compact)
                        .items([
                            ListItem::new("search", "Search")
                                .description("Find anything")
                                .align(ItemAlign::FirstLine)
                                .start_content(Kbd::new("mod+k")),
                            ListItem::new("palette", "Command palette")
                                .start_content(Kbd::new("mod+shift+p")),
                        ]),
                )
                .child(
                    List::new("list-steps")
                        .list_style(ListStyle::Decimal)
                        .items([
                            ListItem::new("step-install", "Install the crate"),
                            ListItem::new("step-init", "Call gpui_asterism::init"),
                            ListItem::new("step-root", "Wrap the window in a Root"),
                        ]),
                )
                .child(
                    List::new("list-groceries")
                        .animated_layout(true)
                        .dividers(true)
                        .reorderable(
                            Reorderable::new(cx.listener(|this, step: &ReorderMove, _, cx| {
                                let rows = &mut this.groceries;
                                if let Some(at) = rows.iter().position(|r| *r == step.key.as_ref())
                                {
                                    let row = rows.remove(at);
                                    // `to` counts the header row, which stays first.
                                    rows.insert(step.to.saturating_sub(1).min(rows.len()), row);
                                    cx.notify();
                                }
                            }))
                            .is_reorderable(|key| key != "header"),
                        )
                        .item(
                            ListItem::new("groceries-header", "Groceries")
                                .description(
                                    "Drag a handle, or press Enter on it and use the arrow keys",
                                )
                                .item_key("header"),
                        )
                        .items(
                            self.groceries
                                .iter()
                                .map(|&key| ListItem::new(key, key).item_key(key)),
                        ),
                )
                .child(
                    ScrollableArea::new("list-orders-scroll", "Orders")
                        .height(px(240.0))
                        .child(
                            List::new("list-orders")
                                .header("Ten thousand orders, only those in view built")
                                .dividers(true)
                                .virtual_items(10_000, |index, _, _| {
                                    ListItem::new(index, format!("Order {}", index + 1))
                                        .description("Ready to ship")
                                        .on_click(|_, _, _| {})
                                }),
                        ),
                )
        });

        let file = |name: &'static str| {
            TreeListItem::new(name, name)
                .selected(self.open_file == name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_file = name.into();
                    cx.notify();
                }))
        };
        let trees = shown.has("TreeList").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    TreeList::new("tree-files")
                        .header("Files")
                        .animated_layout(true)
                        .items([
                            TreeListItem::new("src", "src").expanded(true).items([
                                TreeListItem::new("components", "components")
                                    .expanded(true)
                                    .items([
                                        file("button.rs"),
                                        file("tree_list.rs").end_content(
                                            Badge::new("New").variant(BadgeVariant::Info),
                                        ),
                                    ]),
                                TreeListItem::new("theme", "theme").items([file("mod.rs")]),
                                file("lib.rs"),
                            ]),
                            TreeListItem::new("target", "target")
                                .description("Ignored by git")
                                .disabled(true),
                            file("README.md"),
                        ]),
                )
                .child(
                    TreeList::new("tree-teams")
                        .aria_label("Teams")
                        .animated_layout(true)
                        .variant(TreeListVariant::NoGuides)
                        .density(TreeListDensity::Compact)
                        .item(
                            TreeListItem::new("design", "Design")
                                .expanded(true)
                                .end_content(Badge::new("2"))
                                .items([
                                    TreeListItem::new("systems", "Systems").start_content(
                                        StatusDot::new(
                                            "team-systems",
                                            StatusDotVariant::Success,
                                            "Online",
                                        ),
                                    ),
                                    TreeListItem::new("research", "Research").start_content(
                                        StatusDot::new(
                                            "team-research",
                                            StatusDotVariant::Warning,
                                            "Away",
                                        ),
                                    ),
                                ]),
                        )
                        .item(
                            TreeListItem::new("engineering", "Engineering")
                                .item(TreeListItem::new("platform", "Platform")),
                        ),
                )
        });

        let cards = shown.has("Card").then(|| {
            row().items_start().children(
                [
                    ("Default", CardVariant::Default, Elevation::None),
                    ("Muted", CardVariant::Muted, Elevation::None),
                    ("Blue", CardVariant::Blue, Elevation::None),
                    ("Elevated", CardVariant::Default, Elevation::High),
                ]
                .map(|(title, variant, elevation)| {
                    Card::new()
                        .variant(variant)
                        .elevation(elevation)
                        .w(px(170.0))
                        .gap_1()
                        .child(Text::new(title).role(TextRole::Label))
                        .child(
                            Text::new("Cards group one item.")
                                .role(TextRole::Supporting)
                                .color(TextColor::Secondary),
                        )
                }),
            )
        });

        let clickable_cards = shown.has("ClickableCard").then(|| {
            row().items_start().children([
                ClickableCard::new("clickable-open", "Open project")
                    .w(px(200.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.card_opens += 1;
                        cx.notify();
                    }))
                    .child(Text::new("Open project").role(TextRole::Label))
                    .child(
                        Text::new(format!("Opened {} times", self.card_opens))
                            .role(TextRole::Supporting)
                            .color(TextColor::Secondary),
                    )
                    .into_any_element(),
                ClickableCard::new("clickable-docs", "Documentation")
                    .href("https://github.com/facebook/astryx")
                    .variant(CardVariant::Muted)
                    .w(px(200.0))
                    .child(Text::new("Documentation").role(TextRole::Label))
                    .child(
                        Text::new("Opens in your browser")
                            .role(TextRole::Supporting)
                            .color(TextColor::Secondary),
                    )
                    .into_any_element(),
                ClickableCard::new("clickable-team", "Team")
                    .elevation(Elevation::Low)
                    .w(px(200.0))
                    .gap_2()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.card_opens += 1;
                        cx.notify();
                    }))
                    .child(Text::new("Team").role(TextRole::Label))
                    .child(
                        div()
                            .flex()
                            .child(Button::new("clickable-invite", "Invite").size(ElementSize::Sm)),
                    )
                    .into_any_element(),
                ClickableCard::new("clickable-archived", "Archived")
                    .disabled(true)
                    .w(px(200.0))
                    .child(Text::new("Archived").role(TextRole::Label))
                    .child(
                        Text::new("Disabled")
                            .role(TextRole::Supporting)
                            .color(TextColor::Secondary),
                    )
                    .into_any_element(),
            ])
        });
        let selectable_cards = shown.has("SelectableCard").then(|| {
            row().items_start().children(
                [
                    (
                        "selectable-starter",
                        "Starter",
                        "For small teams",
                        CardVariant::Default,
                    ),
                    (
                        "selectable-pro",
                        "Pro",
                        "For growing teams",
                        CardVariant::Default,
                    ),
                    (
                        "selectable-muted",
                        "Muted",
                        "A muted card",
                        CardVariant::Muted,
                    ),
                    (
                        "selectable-green",
                        "Green",
                        "A hue's own ring",
                        CardVariant::Green,
                    ),
                ]
                .map(|(id, title, note, variant)| {
                    SelectableCard::new(id, title)
                        .variant(variant)
                        .selected(self.selected_cards.contains(id))
                        .on_change(cx.listener(move |this, selected: &bool, _, cx| {
                            if *selected {
                                this.selected_cards.insert(id);
                            } else {
                                this.selected_cards.remove(id);
                            }
                            cx.notify();
                        }))
                        .w(px(170.0))
                        .child(Text::new(title).role(TextRole::Label))
                        .child(
                            Text::new(note)
                                .role(TextRole::Supporting)
                                .color(TextColor::Secondary),
                        )
                        .into_any_element()
                })
                .into_iter()
                .chain([SelectableCard::new("selectable-disabled", "Archived")
                    .selected(true)
                    .disabled(true)
                    .w(px(170.0))
                    .child(Text::new("Archived").role(TextRole::Label))
                    .child(
                        Text::new("Disabled")
                            .role(TextRole::Supporting)
                            .color(TextColor::Secondary),
                    )
                    .into_any_element()]),
            )
        });
        let plan_card = |value: &'static str, title: &'static str, note: &'static str| {
            SelectableCard::new(value, title)
                .value(value)
                .child(Text::new(title).role(TextRole::Label))
                .child(
                    Text::new(note)
                        .role(TextRole::Supporting)
                        .color(TextColor::Secondary),
                )
        };
        let card_groups = shown.has("SelectableCardGroup").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_6()
                .child(
                    SelectableCardGroup::new("plan", "Plan")
                        .description("Billed monthly; change it any time.")
                        .value(self.plan.clone())
                        .on_change(cx.listener(|this, value: &[SharedString], _, cx| {
                            this.plan = value.to_vec();
                            cx.notify();
                        }))
                        .children(
                            [
                                ("starter", "Starter", "For small teams"),
                                ("pro", "Pro", "For growing teams"),
                                ("enterprise", "Enterprise", "Talk to sales"),
                            ]
                            .map(|(value, title, note)| {
                                plan_card(value, title, note)
                                    .disabled(value == "enterprise")
                                    .w(px(170.0))
                            }),
                        ),
                )
                .child(
                    SelectableCardGroup::new("support", "Support")
                        .description("Optional; choose it again to clear it.")
                        .kind(SelectableCardGroupType::SingleClearable)
                        .value(self.support.clone())
                        .on_change(cx.listener(|this, value: &[SharedString], _, cx| {
                            this.support = value.to_vec();
                            cx.notify();
                        }))
                        .children(
                            [
                                ("priority", "Priority", "Answers within an hour"),
                                ("dedicated", "Dedicated", "A named engineer"),
                            ]
                            .map(|(value, title, note)| plan_card(value, title, note).w(px(170.0))),
                        ),
                )
                .child(
                    SelectableCardGroup::new("addons", "Add-ons")
                        .kind(SelectableCardGroupType::Multiple)
                        .orientation(Axis::Vertical)
                        .value(self.addons.clone())
                        .on_change(cx.listener(|this, value: &[SharedString], _, cx| {
                            this.addons = value.to_vec();
                            cx.notify();
                        }))
                        .children(
                            [
                                ("backups", "Backups", "Daily, kept for 30 days"),
                                ("support", "Priority support", "Answers within an hour"),
                            ]
                            .map(|(value, title, note)| plan_card(value, title, note).w(px(260.0))),
                        ),
                )
        });
        let sections = shown.has("Section and Toolbar").then(|| {
            row()
                .items_start()
                .child(
                    Card::new()
                        .w(px(300.0))
                        .gap_3()
                        .child(
                            Toolbar::new("card-toolbar", "Document")
                                .dividers([SectionDivider::Bottom])
                                .start(
                                    Button::new("toolbar-back", "Back")
                                        .variant(ButtonVariant::Ghost),
                                )
                                .center(Text::new("Draft").role(TextRole::Label))
                                .end(
                                    Button::new("toolbar-edit", "Edit")
                                        .variant(ButtonVariant::Ghost),
                                )
                                .end(Button::new("toolbar-share", "Share")),
                        )
                        .child(
                            Text::new("Sections reach the card's edges.")
                                .color(TextColor::Secondary),
                        )
                        .child(
                            Section::new()
                                .variant(SectionVariant::Muted)
                                .dividers([SectionDivider::Top])
                                .child(
                                    Text::new("A muted footer section.").role(TextRole::Supporting),
                                ),
                        ),
                )
                .child(
                    div().w(px(220.0)).child(
                        Toolbar::new("tools", "Tools")
                            .orientation(Axis::Vertical)
                            .variant(SectionVariant::Muted)
                            .start(
                                Button::new("tool-select", "Select").variant(ButtonVariant::Ghost),
                            )
                            .start(Button::new("tool-draw", "Draw").variant(ButtonVariant::Ghost))
                            .end(
                                Button::new("tool-erase", "Erase")
                                    .variant(ButtonVariant::Secondary),
                            ),
                    ),
                )
        });

        let layouts = shown.has("Layout").then(|| {
            row()
                .items_start()
                .child(
                    Card::new().w(px(260.0)).child(
                        Layout::new()
                            .header(LayoutHeader::new().child(Heading::new(4, "Files")))
                            .content(
                                LayoutContent::new().child(
                                    Text::new(
                                        "Without a divider the header shares one gap with \
                                     the content.",
                                    )
                                    .color(TextColor::Secondary),
                                ),
                            )
                            .footer(
                                LayoutFooter::new()
                                    .has_divider(true)
                                    .child(row().child(Button::new("layout-add", "Add file"))),
                            ),
                    ),
                )
                .child(
                    Card::new().w(px(340.0)).child(
                        Layout::new()
                            .header(
                                LayoutHeader::new()
                                    .has_divider(true)
                                    .child(Heading::new(4, "Mail")),
                            )
                            .start(
                                LayoutPanel::new().width(px(110.0)).has_divider(true).child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(Text::new("Inbox").role(TextRole::Label))
                                        .child(Text::new("Sent").color(TextColor::Secondary))
                                        .child(Text::new("Archive").color(TextColor::Secondary)),
                                ),
                            )
                            .content(
                                LayoutContent::new().child(
                                    Text::new(
                                        "Regions take the card's padding, and dividers reach \
                                     its edges.",
                                    )
                                    .color(TextColor::Secondary),
                                ),
                            ),
                    ),
                )
        });

        let popover_content = |title: &'static str, body: &'static str| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(Text::new(title).role(TextRole::Label))
                .child(
                    Text::new(body)
                        .role(TextRole::Supporting)
                        .color(TextColor::Secondary),
                )
        };
        let details = self.details;
        let popovers = shown.has("Popover").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    row()
                        .child(
                            Popover::new("popover-below", Button::new("below", "Below")).content(
                                popover_content("Below", "Lines up with the trigger's start."),
                            ),
                        )
                        .child(
                            Popover::new("popover-above", Button::new("above", "Above, centered"))
                                .placement(PopoverPlacement::Above)
                                .alignment(PopoverAlignment::Center)
                                .width(px(220.0))
                                .content(popover_content("Above", "A fixed width, centered.")),
                        )
                        .child(
                            Popover::new("popover-end", Button::new("end", "Beside"))
                                .placement(PopoverPlacement::End)
                                .content(popover_content("Beside", "Opens at the trigger's end.")),
                        ),
                )
                .child(
                    row()
                        .child(
                            Popover::new(
                                "popover-details",
                                Button::new(
                                    "details",
                                    if details { "Close details" } else { "Details" },
                                )
                                .variant(ButtonVariant::Primary),
                            )
                            .open(details)
                            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                                this.details = *open;
                                cx.notify();
                            }))
                            .content(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(popover_content(
                                        "Controlled",
                                        "Escape or a click outside closes it.",
                                    ))
                                    .child(
                                        Button::new("details-done", "Done").size(ElementSize::Sm),
                                    ),
                            ),
                        )
                        .child(
                            Text::new(if details {
                                "Details open"
                            } else {
                                "Details closed"
                            })
                            .role(TextRole::Supporting)
                            .color(TextColor::Secondary),
                        ),
                )
        });

        let tooltips = shown.has("Tooltip").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    row()
                        .child(
                            Tooltip::new("tooltip-above", Button::new("tip-above", "Above"))
                                .content("Saves a copy to your drafts"),
                        )
                        .child(
                            Tooltip::new("tooltip-below", Button::new("tip-below", "Below"))
                                .placement(PopoverPlacement::Below)
                                .alignment(PopoverAlignment::Start)
                                .content("Lines up with the trigger's start"),
                        )
                        .child(
                            Tooltip::new("tooltip-end", Button::new("tip-end", "Beside"))
                                .placement(PopoverPlacement::End)
                                .content("Opens at the trigger's end"),
                        ),
                )
                .child(
                    row()
                        .child(Text::new("Retention"))
                        .child(InfoTip::new(
                            "info-retention",
                            "Kept for 30 days, then deleted.",
                        ))
                        .child(
                            InfoTip::new("info-large", "Click to pin; Escape closes.")
                                .size(InfoTipSize::Lg),
                        ),
                )
                .child(
                    row().child(Text::new("Median latency is")).child(
                        Tooltip::text("tooltip-latency", "120 ms")
                            .content("Measured over the last 24 hours"),
                    ),
                )
                .child(
                    row()
                        .child(
                            Tooltip::new("tooltip-off", Button::new("tip-off", "Disabled"))
                                .enabled(false)
                                .content("Never shows"),
                        )
                        .child(
                            Tooltip::new(
                                "tooltip-shown",
                                Button::new("tip-shown", "Shown at start")
                                    .variant(ButtonVariant::Secondary),
                            )
                            .placement(PopoverPlacement::End)
                            // Only on its own page: an open tooltip escapes the
                            // overview tile that clips its trigger.
                            .default_open(tooltip_page)
                            .content("Hover and leave to hide it"),
                        ),
                )
        });

        let hover_cards = shown.has("HoverCard").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    row().child(
                        HoverCard::new(
                            "card-profile",
                            Link::new("card-profile-link", "Ada Lovelace"),
                        )
                        // Only on its own page, as the tooltip's: an open card
                        // escapes the overview tile that clips its trigger.
                        .default_open(hover_card_page)
                        .content(
                            VStack::new()
                                .gap(SpacingStep::S1)
                                .child(Heading::new(4, "Ada Lovelace"))
                                .child(
                                    Text::new("Wrote the first published program.")
                                        .role(TextRole::Supporting)
                                        .color(TextColor::Secondary),
                                ),
                        ),
                    ),
                )
                .child(
                    row().child(Text::new("Deployed by")).child(
                        HoverCard::text("card-deploy", "the release bot")
                            .placement(PopoverPlacement::Below)
                            .alignment(PopoverAlignment::Start)
                            .content("Runs every weekday at 09:00 UTC"),
                    ),
                )
        });

        let outlines = shown.has("Outline").then(|| {
            div()
                .flex()
                .gap_4()
                .h(px(240.0))
                .child(
                    ScrollableArea::new("outline-document", "Article")
                        .scroll_handle(self.outline_headings.scroll_handle())
                        .min_w_0()
                        .flex_1()
                        .h_full()
                        .child(
                            Markdown::new("outline-markdown", OUTLINE_DOCUMENT)
                                .headings(&self.outline_headings),
                        ),
                )
                .child(
                    div().w(px(200.0)).flex_none().child(
                        Outline::new("outline-demo", OutlineItem::from_markdown(OUTLINE_DOCUMENT))
                            .headings(&self.outline_headings),
                    ),
                )
        });

        let links = shown.has("Link").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    row()
                        .child(
                            Link::new("link-docs", "Documentation")
                                .href("https://github.com/meta/astryx"),
                        )
                        .child(
                            Link::new("link-underlined", "Underlined")
                                .href("https://github.com/meta/astryx")
                                .underline(true),
                        )
                        .child(
                            Link::new("link-external", "Astryx on GitHub")
                                .href("https://github.com/meta/astryx")
                                .external(true),
                        ),
                )
                .child(
                    row()
                        .child(
                            Link::new("link-action", "Count a click")
                                .tooltip("Runs an action instead of opening a URL")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.clicks += 1;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Link::new("link-secondary", "Secondary")
                                .href("https://github.com/meta/astryx")
                                .color(TextColor::Secondary),
                        )
                        .child(
                            Link::new("link-disabled", "Disabled")
                                .href("https://github.com/meta/astryx")
                                .disabled(true),
                        ),
                )
        });

        let field_statuses = shown.has("FieldStatus").then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(t.space.s3))
                .max_w(px(360.0))
                .child(
                    div()
                        .flex()
                        // The status comes first so the control paints over the
                        // part of it that reaches behind; the reversed column
                        // still shows it below.
                        .flex_col_reverse()
                        .child(FieldStatus::new(
                            InputStatusType::Error,
                            "Use an address with a domain, such as name@example.com",
                        ))
                        .child(
                            div()
                                .h(px(t.size.element_md))
                                .px(px(t.space.s3))
                                .flex()
                                .items_center()
                                .rounded(px(t.radius.element))
                                .border_1()
                                .border_color(t.color.error.hsla())
                                .bg(t.color.background_surface.hsla())
                                .child(Text::new("name@example")),
                        ),
                )
                .children(
                    [
                        (InputStatusType::Warning, "This will be visible to others"),
                        (InputStatusType::Success, "Username is available"),
                    ]
                    .map(|(status, message)| {
                        FieldStatus::new(status, message).placement(FieldStatusPlacement::Detached)
                    }),
                )
        });

        let icons = shown.has("Icon").then(|| {
            const HEART: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12 21 3.5 12.5a5.5 5.5 0 0 1 8.5-7 5.5 5.5 0 0 1 8.5 7z"/></svg>"#;
            VStack::new()
                .gap(SpacingStep::S4)
                .child(
                    row().gap_5().items_center().children(
                        [IconSize::Xsm, IconSize::Sm, IconSize::Md, IconSize::Lg]
                            .map(|size| Icon::new(IconName::Search).size(size)),
                    ),
                )
                .child(
                    row().gap_5().items_center().children(
                        [
                            (IconName::Success, IconColor::Success),
                            (IconName::Warning, IconColor::Warning),
                            (IconName::Error, IconColor::Error),
                            (IconName::Info, IconColor::Info),
                            (IconName::Calendar, IconColor::Accent),
                            (IconName::Copy, IconColor::Secondary),
                        ]
                        .map(|(name, color)| Icon::new(name).color(color)),
                    ),
                )
                .child(
                    row()
                        .gap(px(t.space.s2))
                        .items_center()
                        .child(Icon::svg(HEART).color(IconColor::Red))
                        .child(Text::new("An SVG of the app's own")),
                )
        });

        let nav_icons = shown.has("NavIcon").then(|| {
            row()
                .gap_5()
                .items_center()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(t.space.s2))
                        .child(NavIcon::new("✦"))
                        .child(Heading::new(4, "Dashboard")),
                )
                .child(NavIcon::new(
                    Text::new("A")
                        .weight(TextWeight::Bold)
                        .color(TextColor::Inherit),
                ))
                .child(NavIcon::new(
                    Spinner::new("nav-icon-spinner")
                        .size(SpinnerSize::Sm)
                        .shade(SpinnerShade::Inherit),
                ))
        });

        let breadcrumbs = shown.has("Breadcrumbs").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    Breadcrumbs::new("breadcrumbs-default")
                        .child(
                            BreadcrumbItem::new("crumb-home", "Home").href("https://example.com"),
                        )
                        .child(BreadcrumbItem::new("crumb-projects", "Projects").menu([
                            DropdownMenuItem::new("Asterism"),
                            DropdownMenuItem::new("Token exporter"),
                            DropdownMenuItem::new("Parity harness"),
                        ]))
                        .child(BreadcrumbItem::new("crumb-project", "Asterism")),
                )
                .child(
                    Breadcrumbs::new("breadcrumbs-supporting")
                        .variant(BreadcrumbsVariant::Supporting)
                        .separator("›")
                        .child(
                            BreadcrumbItem::new("crumb-back", "Settings")
                                .start_icon(Text::new("✦").color(TextColor::Inherit))
                                .on_click(|_, _, _| {}),
                        )
                        .child(BreadcrumbItem::new("crumb-here", "Appearance")),
                )
        });

        let steps = || {
            [
                Step::new("Account").description("Email and password"),
                Step::new("Profile").description("Your name"),
                Step::new("Payment").status(StepStatus::Warning),
                Step::new("Review").optional(true),
            ]
        };
        let calendars = shown.has("Calendar").then(|| {
            let due = self
                .due
                .map_or_else(|| "Pick a weekday".to_owned(), |date| format!("Due {date}"));
            let stay = self.stay.map_or_else(
                || "Pick 2 to 21 nights".to_owned(),
                |stay| format!("{} to {}", stay.start, stay.end),
            );
            row()
                .items_start()
                .gap_6()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            Calendar::new("calendar-due")
                                .value(self.due)
                                .week_numbers(true)
                                .date_constraint(|date| {
                                    !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday)
                                })
                                .on_change(cx.listener(|this, value: &CalendarValue, _, cx| {
                                    this.due = value.date();
                                    cx.notify();
                                })),
                        )
                        .child(Text::new(due).role(TextRole::Supporting)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            Calendar::new("calendar-stay")
                                .value(self.stay)
                                .months(2)
                                .min_range_span(3)
                                .max_range_span(22)
                                .on_change(cx.listener(|this, value: &CalendarValue, _, cx| {
                                    this.stay = value.range();
                                    cx.notify();
                                })),
                        )
                        .child(Text::new(stay).role(TextRole::Supporting)),
                )
        });
        let date_inputs = shown.has("DateInput").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_5()
                .w(px(320.0))
                .child(
                    DateInput::new("date-due", "Due date")
                        .description("A weekday; type it or pick it.")
                        .has_clear(true)
                        .date_constraint(|date| {
                            !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday)
                        })
                        .value(self.due)
                        .on_change(cx.listener(|this, value: &Option<Date>, _, cx| {
                            this.due = *value;
                            cx.notify();
                        })),
                )
                .child(
                    DateInput::new("date-launch", "Launch (June or July)")
                        .optional(true)
                        .format(DateInputFormat::DateWeekday)
                        .months(2)
                        .min(Date::constant(2026, 6, 1))
                        .max(Date::constant(2026, 7, 31))
                        .value(self.launch)
                        .on_change(cx.listener(|this, value: &Option<Date>, _, cx| {
                            this.launch = *value;
                            cx.notify();
                        })),
                )
                .child(
                    DateInput::new("date-review", "Review (small, warning)")
                        .size(ElementSize::Sm)
                        .format(DateInputFormat::Date)
                        .value(Date::constant(2026, 6, 19))
                        .status(InputStatus::warning("The office is closed that day")),
                )
                .child(
                    DateInput::new("date-signed", "Signed")
                        .value(Date::constant(2026, 6, 24))
                        .disabled(true)
                        .disabled_message("Set when both sides sign"),
                )
        });
        let date_range_inputs = shown.has("DateRangeInput").then(|| {
            let june = |start, end| {
                DateRange::new(Date::constant(2026, 6, start), Date::constant(2026, 6, end))
            };
            div()
                .flex()
                .flex_col()
                .gap_5()
                .w(px(320.0))
                .child(
                    DateRangeInput::new("range-stay", "Stay")
                        .description("2 to 21 nights.")
                        .min_range_span(3)
                        .max_range_span(22)
                        .presets([
                            DateRangePreset::new("First week of June", june(1, 7)),
                            DateRangePreset::new("Mid June", june(8, 21)),
                            DateRangePreset::new("All of June", june(1, 30)),
                        ])
                        .value(self.stay)
                        .on_change(cx.listener(|this, value: &Option<DateRange>, _, cx| {
                            this.stay = *value;
                            cx.notify();
                        })),
                )
                .child(
                    DateRangeInput::new("range-report", "Report (small, one month)")
                        .size(ElementSize::Sm)
                        .months(1)
                        .has_clear(false)
                        .value(self.report)
                        .on_change(cx.listener(|this, value: &Option<DateRange>, _, cx| {
                            this.report = *value;
                            cx.notify();
                        }))
                        .status(InputStatus::warning("Figures after June 15 are estimates")),
                )
                .child(
                    DateRangeInput::new("range-audit", "Audit")
                        .value(june(8, 12))
                        .disabled(true)
                        .disabled_message("Set by the auditor"),
                )
        });
        let time_inputs = shown.has("TimeInput").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_5()
                .w(px(320.0))
                .child(
                    TimeInput::new("time-start", "Start time")
                        .description("From 9 AM to 5 PM; Up and Down step 15 minutes.")
                        .has_clear(true)
                        .min(Time::constant(9, 0, 0, 0))
                        .max(Time::constant(17, 0, 0, 0))
                        .increment(15)
                        .value(self.start)
                        .on_change(cx.listener(|this, value: &Option<Time>, _, cx| {
                            this.start = *value;
                            cx.notify();
                        })),
                )
                .child(
                    TimeInput::new("time-lap", "Lap (24 hours, seconds)")
                        .optional(true)
                        .hour_format(HourFormat::TwentyFourHour)
                        .has_seconds(true)
                        .value(self.lap)
                        .on_change(cx.listener(|this, value: &Option<Time>, _, cx| {
                            this.lap = *value;
                            cx.notify();
                        })),
                )
                .child(
                    TimeInput::new("time-review", "Review (small, warning)")
                        .size(ElementSize::Sm)
                        .value(Time::constant(12, 15, 0, 0))
                        .status(InputStatus::warning("Close to lunch")),
                )
                .child(
                    TimeInput::new("time-closing", "Closing time")
                        .value(Time::constant(18, 0, 0, 0))
                        .disabled(true)
                        .disabled_message("Set by the building"),
                )
        });
        let date_time_inputs = shown.has("DateTimeInput").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_5()
                .w(px(420.0))
                .max_w_full()
                .child(
                    DateTimeInput::new("date-time-meeting", "Meeting")
                        .description("A weekday; press the time for one every half hour.")
                        .has_clear(true)
                        .date_constraint(|date| {
                            !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday)
                        })
                        .time_option_interval(30)
                        .value(self.meeting)
                        .on_change(cx.listener(|this, value: &Option<DateTime>, _, cx| {
                            this.meeting = *value;
                            cx.notify();
                        })),
                )
                .child(
                    DateTimeInput::new("date-time-departure", "Departure (24 hours)")
                        .optional(true)
                        .hour_format(HourFormat::TwentyFourHour)
                        .time_increment(5)
                        .min(DateTime::constant(2026, 6, 15, 9, 0, 0, 0))
                        .max(DateTime::constant(2026, 7, 31, 18, 0, 0, 0))
                        .value(self.departure)
                        .on_change(cx.listener(|this, value: &Option<DateTime>, _, cx| {
                            this.departure = *value;
                            cx.notify();
                        })),
                )
                .child(
                    div().w(px(240.0)).child(
                        DateTimeInput::new("date-time-review", "Review (small, narrow)")
                            .size(ElementSize::Sm)
                            .value(DateTime::constant(2026, 6, 19, 12, 15, 0, 0))
                            .status(InputStatus::warning("Close to lunch")),
                    ),
                )
                .child(
                    DateTimeInput::new("date-time-release", "Release")
                        .value(DateTime::constant(2026, 6, 24, 10, 0, 0, 0))
                        .disabled(true)
                        .disabled_message("Set by the release manager"),
                )
        });
        let steppers = shown.has("Stepper").then(|| {
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap_6()
                .child(
                    Stepper::new("stepper-clickable", self.checkout_step)
                        .label("Checkout")
                        .steps(steps())
                        .on_step_click(cx.listener(|this, step: &usize, _, cx| {
                            this.checkout_step = *step;
                            cx.notify();
                        })),
                )
                .child(
                    Stepper::new("stepper-on-track", self.checkout_step)
                        .indicator_position(StepIndicatorPosition::OnTrack)
                        .density(StepperDensity::Compact)
                        .steps(steps().map(|step| step.indicator(StepIndicator::Number))),
                )
                .child(
                    div().w(px(320.0)).child(
                        Stepper::new("stepper-collapsed", self.checkout_step)
                            .steps(steps())
                            .on_step_click(cx.listener(|this, step: &usize, _, cx| {
                                this.checkout_step = *step;
                                cx.notify();
                            })),
                    ),
                )
                .child(
                    Stepper::new("stepper-vertical", self.checkout_step)
                        .orientation(Axis::Vertical)
                        .step(Step::new("Account").description("Email and password"))
                        .step(
                            Step::new("Profile")
                                .description("Your name")
                                .child(Text::new("Shown under the step it belongs to.")),
                        )
                        .step(Step::new("Payment").disabled(true))
                        .step(Step::new("Review")),
                )
        });

        let citations = shown.has("Citation").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    row()
                        .items_center()
                        .gap_1()
                        .child(Text::new("Revenue grew 12% year over year"))
                        .child(
                            Citation::new("citation-number", 1)
                                .title("Annual report")
                                .url("https://example.com/report")
                                .variant(CitationVariant::Number),
                        )
                        .child(
                            Citation::new("citation-number-inert", 2)
                                .variant(CitationVariant::Number),
                        ),
                )
                .child(
                    row()
                        .items_center()
                        .gap_2()
                        .child(Citation::new("citation-label", 1).title("Annual report"))
                        .child(
                            Citation::new("citation-icon", 2)
                                .title("Design notes")
                                .url("https://example.com/notes")
                                .icon(Text::new("✦").color(TextColor::Inherit)),
                        )
                        .child(
                            Citation::new("citation-long", 3)
                                .title("Quarterly financial results and outlook for investors")
                                .url("https://example.com/results"),
                        ),
                )
        });

        let status_dots = shown.has("StatusDot").then(|| {
            row().gap_5().children(
                [
                    (StatusDotVariant::Success, "Online"),
                    (StatusDotVariant::Warning, "Degraded"),
                    (StatusDotVariant::Error, "Down"),
                    (StatusDotVariant::Accent, "Deploying"),
                    (StatusDotVariant::Neutral, "Paused"),
                ]
                .into_iter()
                .map(|(variant, label)| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(t.space.s2))
                        .child(
                            StatusDot::new(
                                SharedString::from(format!("dot-{label}")),
                                variant,
                                label,
                            )
                            .pulsing(variant == StatusDotVariant::Accent)
                            .tooltip(format!("The service is {}", label.to_lowercase())),
                        )
                        .child(Text::new(label))
                }),
            )
        });

        let skeletons = shown.has("Skeleton").then(|| {
            div()
                .flex()
                .items_center()
                .gap(px(t.space.s3))
                .child(
                    Skeleton::new("skeleton-avatar")
                        .width(px(40.0))
                        .height(px(40.0))
                        .radius(SkeletonRadius::Rounded),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap(px(t.space.s2))
                        .child(
                            Skeleton::new("skeleton-title")
                                .width(px(160.0))
                                .height(px(14.0))
                                .index(1),
                        )
                        .child(Skeleton::new("skeleton-line").height(px(12.0)).index(2)),
                )
        });

        let tile = |label: &'static str| {
            div()
                .px(px(t.space.s3))
                .py(px(t.space.s2))
                .rounded(px(t.radius.element))
                .bg(t.color.background_muted.hsla())
                .child(Text::new(label))
        };
        let stacks = shown.has("Stack").then(|| {
            VStack::new()
                .gap(SpacingStep::S3)
                .child(
                    HStack::new()
                        .gap(SpacingStep::S2)
                        .child(tile("One"))
                        .child(tile("Two"))
                        .child(tile("Three")),
                )
                .child(
                    HStack::new()
                        .justify(StackAlign::Between)
                        .v_align(StackAlign::Center)
                        .child(Text::new("Spread to the edges"))
                        .child(Button::new("stack-action", "Action").size(ElementSize::Sm)),
                )
                .child(
                    HStack::new()
                        .gap(SpacingStep::S2)
                        .child(tile("Static"))
                        .child(
                            StackItem::new()
                                .size(StackItemSize::Fill)
                                .child(tile("Fills the rest")),
                        )
                        .child(tile("Static")),
                )
        });

        let grids = shown.has("Grid").then(|| {
            VStack::new()
                .w(px(440.0))
                .max_w_full()
                .gap(SpacingStep::S3)
                .child(
                    Grid::new("grid-responsive")
                        .columns(GridColumns::min_width(120.0).max(4))
                        .gap(SpacingStep::S2)
                        .children(["One", "Two", "Three", "Four", "Five", "Six"].map(tile)),
                )
                .child(
                    Grid::new("grid-masonry")
                        .columns(3)
                        .gap(SpacingStep::S2)
                        .row_height(44.0)
                        .span(GridSpan::new().rows(2).child(tile("Two rows").h_full()))
                        .child(tile("One"))
                        .child(tile("Two"))
                        .span(GridSpan::new().columns(2).child(tile("Two columns"))),
                )
        });

        let collapsibles = shown.has("Collapsible").then(|| {
            VStack::new()
                .gap(SpacingStep::S5)
                .child(
                    CollapsibleGroup::new("faq")
                        .animated_layout(true)
                        .dividers(true)
                        .default_value(["shipping"])
                        .child(
                            Collapsible::new("faq-shipping", "Shipping")
                                .value("shipping")
                                .child(Text::new("Orders ship in two business days.")),
                        )
                        .child(
                            Collapsible::new("faq-returns", "Returns")
                                .value("returns")
                                .child(Text::new("Return anything within thirty days, free.")),
                        )
                        .child(
                            Collapsible::new("faq-warranty", "Warranty")
                                .value("warranty")
                                .child(Text::new("Every product carries a one-year warranty.")),
                        ),
                )
                .child(
                    Collapsible::new("collapsible-start", "Chevron at the start")
                        .chevron_position(CollapsibleChevronPosition::Start)
                        .default_open(false)
                        .child(Text::new("Opens and closes on its own.")),
                )
        });
        let dividers = shown.has("Divider").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(Divider::horizontal())
                .child(Divider::horizontal().variant(DividerVariant::Strong))
                .child(Divider::horizontal().label("or"))
                .child(Divider::horizontal().full_bleed(true))
                .child(
                    row()
                        .h(px(40.0))
                        .child(Text::new("Left"))
                        .child(Divider::vertical())
                        .child(Text::new("Right")),
                )
        });

        // Records which action of the actions menu ran.
        let act = |action: &'static str| {
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.last_action = action.into();
                cx.notify();
            })
        };
        let selectors = shown.has("Selector").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .w(px(320.0))
                .child(
                    Selector::new("sel-fruit", "Favorite food")
                        .description("Sections, descriptions and a clear button.")
                        .has_clear(true)
                        .when_some(self.fruit.clone(), Selector::value)
                        .options([
                            SelectorEntry::Section(
                                SelectorSection::new().title("Fruit").options([
                                    SelectorOption::new("apple", "Apple")
                                        .description("Crisp and sweet"),
                                    SelectorOption::new("banana", "Banana"),
                                    SelectorOption::new("pear", "Pear").disabled(true),
                                ]),
                            ),
                            SelectorEntry::Divider,
                            SelectorEntry::Section(
                                SelectorSection::new()
                                    .title("Grain")
                                    .options([SelectorOption::new("oats", "Oats")]),
                            ),
                        ])
                        .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                            this.fruit = Some(value.clone());
                            cx.notify();
                        }))
                        .on_clear(cx.listener(|this, _, _, cx| {
                            this.fruit = None;
                            cx.notify();
                        })),
                )
                .child(
                    Selector::new("sel-tz", "Timezone (searchable)")
                        .has_search(true)
                        .when_some(self.timezone.clone(), Selector::value)
                        .options([
                            SelectorOption::new("utc", "UTC"),
                            SelectorOption::new("est", "Eastern (US)"),
                            SelectorOption::new("pst", "Pacific (US)"),
                            SelectorOption::new("cet", "Central European"),
                            SelectorOption::new("jst", "Japan Standard"),
                        ])
                        .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                            this.timezone = Some(value.clone());
                            cx.notify();
                        })),
                )
                .child(
                    row()
                        .child(
                            Selector::new("sel-sort", "Sort")
                                .label_hidden(true)
                                .variant(SelectorVariant::Secondary)
                                .value(self.sort_by.clone())
                                .options(["Newest", "Oldest", "Name"])
                                .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                                    this.sort_by = value.clone();
                                    cx.notify();
                                })),
                        )
                        .child(
                            Selector::new("sel-sort-ghost", "Sort ghost")
                                .label_hidden(true)
                                .variant(SelectorVariant::Ghost)
                                .value(self.sort_by.clone())
                                .options(["Newest", "Oldest", "Name"])
                                .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                                    this.sort_by = value.clone();
                                    cx.notify();
                                })),
                        ),
                )
                .child({
                    let person = |option: &SelectorOption, _: &mut Window, _: &mut App| {
                        let name = option.label().clone();
                        HStack::new()
                            .gap(SpacingStep::S2)
                            .v_align(StackAlign::Center)
                            .child(
                                Avatar::new(name.clone())
                                    .name(name.clone())
                                    .size(AvatarSize::Xsm),
                            )
                            .child(Text::new(name))
                    };
                    Selector::new("sel-reviewer", "Reviewer")
                        .value(self.reviewer.clone())
                        .options(["Ada Lovelace", "Alan Turing", "Grace Hopper"])
                        .render_option(person)
                        .render_value(person)
                        .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                            this.reviewer = value.clone();
                            cx.notify();
                        }))
                })
                .child(
                    Selector::new("sel-status", "Workspace")
                        .size(ElementSize::Sm)
                        .status(InputStatus::error("Pick a workspace."))
                        .options(["Design", "Core"]),
                )
                .child(
                    Selector::new("sel-region", "Region")
                        .size(ElementSize::Sm)
                        .disabled(true)
                        .disabled_message("Set by your organization's admin")
                        .options(["Europe", "Americas"])
                        .value("Europe"),
                )
        });

        let pick_teams = || {
            cx.listener(|this, value: &[SharedString], _, cx| {
                this.teams = value.to_vec();
                cx.notify();
            })
        };
        let multi_selectors = shown.has("MultiSelector").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .w(px(320.0))
                .child(
                    MultiSelector::new("multi-teams", "Teams")
                        .description("Search, select all, or type a new name to add it.")
                        .has_search(true)
                        .has_select_all(true)
                        .has_clear(true)
                        .has_create(true)
                        .value(self.teams.clone())
                        .options(self.team_options.clone())
                        .on_create(cx.listener(|this, name: &SharedString, _, cx| {
                            this.team_options.push(name.clone());
                            cx.notify();
                        }))
                        .on_change(pick_teams()),
                )
                .child(
                    MultiSelector::new("multi-badges", "Teams as badges")
                        .trigger_display(MultiSelectorTriggerDisplay::Badges)
                        .max_badges(2)
                        .value(self.teams.clone())
                        .options(self.team_options.clone())
                        .on_change(pick_teams()),
                )
                .child(
                    row()
                        .child(
                            MultiSelector::new("multi-labels", "Teams by name")
                                .label_hidden(true)
                                .variant(SelectorVariant::Secondary)
                                .trigger_display(MultiSelectorTriggerDisplay::Labels)
                                .value(self.teams.clone())
                                .options(self.team_options.clone())
                                .on_change(pick_teams()),
                        )
                        .child(
                            MultiSelector::new("multi-ghost", "Teams, ghost")
                                .label_hidden(true)
                                .variant(SelectorVariant::Ghost)
                                .value(self.teams.clone())
                                .options(self.team_options.clone())
                                .on_change(pick_teams()),
                        )
                        .child(
                            MultiSelector::new("multi-own", "Teams, own button")
                                .has_search(true)
                                .value(self.teams.clone())
                                .options(self.team_options.clone())
                                .on_change(pick_teams())
                                .render_trigger(|open, _, _| {
                                    IconButton::new(
                                        "multi-own-button",
                                        "Filter teams",
                                        Icon::new(IconName::Funnel),
                                    )
                                    .selected(open)
                                }),
                        ),
                )
                .child(
                    MultiSelector::new("multi-disabled", "Regions")
                        .size(ElementSize::Sm)
                        .disabled(true)
                        .disabled_message("Set by your organization's admin")
                        .value(["Europe", "Asia"])
                        .options(["Europe", "Americas", "Asia"]),
                )
        });

        let context_menus = shown.has("ContextMenu").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    ContextMenu::new("context-file")
                        .label("File actions")
                        .item(ContextMenuItem::new("Open").on_click(act("Open")))
                        .item(
                            ContextMenuItem::new("Rename")
                                .end_content(Kbd::new("F2"))
                                .on_click(act("Rename")),
                        )
                        .item(
                            ContextMenuSubMenu::new("Move to")
                                .child(ContextMenuItem::new("Inbox").on_click(act("Move to Inbox")))
                                .child(
                                    ContextMenuItem::new("Archive")
                                        .on_click(act("Move to Archive")),
                                ),
                        )
                        .item(ContextMenuItem::new("Share").disabled(true))
                        .item(ContextMenuDivider::new())
                        .item(
                            ContextMenuItem::new("Delete")
                                .variant(DropdownMenuItemVariant::Destructive)
                                .on_click(act("Delete")),
                        )
                        .w_full()
                        .child(
                            Card::new().child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_start()
                                    .gap_2()
                                    .child(Text::new("report-final.pdf"))
                                    .child(
                                        Text::new(
                                            "Right-click anywhere on this card, or focus the \
                                         button and press Shift-F10.",
                                        )
                                        .color(TextColor::Secondary),
                                    )
                                    .child(
                                        Button::new("context-file-button", "Details")
                                            .variant(ButtonVariant::Secondary)
                                            .size(ElementSize::Sm)
                                            .on_click(act("Details")),
                                    ),
                            ),
                        ),
                )
                .child(
                    Text::new(SharedString::from(format!(
                        "Last action: {}.",
                        self.last_action
                    )))
                    .color(TextColor::Secondary),
                )
        });
        let menus = shown.has("DropdownMenu").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    row()
                        .child(
                            DropdownMenu::new("menu-actions")
                                .button(Button::new("menu-actions-button", "Actions"))
                                .child(DropdownMenuItem::new("Edit").on_click(act("Edit")))
                                .child(
                                    DropdownMenuItem::new("Duplicate")
                                        .description("Makes a copy beside it")
                                        .on_click(act("Duplicate")),
                                )
                                .child(DropdownMenuItem::new("Share").disabled(true))
                                .child(
                                    DropdownMenuSubMenu::new("Move to")
                                        .child(
                                            DropdownMenuItem::new("Inbox")
                                                .on_click(act("Move to Inbox")),
                                        )
                                        .child(
                                            DropdownMenuItem::new("Archive")
                                                .on_click(act("Move to Archive")),
                                        )
                                        .child(
                                            DropdownMenuSubMenu::new("Project")
                                                .child(
                                                    DropdownMenuItem::new("Design")
                                                        .on_click(act("Move to Design")),
                                                )
                                                .child(
                                                    DropdownMenuItem::new("Core")
                                                        .on_click(act("Move to Core")),
                                                ),
                                        ),
                                )
                                .child(DropdownMenuDivider::new())
                                .child(
                                    DropdownMenuItem::new("Delete")
                                        .variant(DropdownMenuItemVariant::Destructive)
                                        .on_click(act("Delete")),
                                ),
                        )
                        .child(
                            DropdownMenu::new("menu-columns")
                                .button(
                                    Button::new("menu-columns-button", "Columns")
                                        .variant(ButtonVariant::Ghost),
                                )
                                .child(
                                    DropdownMenuCheckboxItem::new("Owner")
                                        .checked(self.show_owner)
                                        .on_change(cx.listener(|this, show: &bool, _, cx| {
                                            this.show_owner = *show;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    DropdownMenuCheckboxItem::new("Size")
                                        .description("In bytes")
                                        .checked(self.show_size)
                                        .on_change(cx.listener(|this, show: &bool, _, cx| {
                                            this.show_size = *show;
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            DropdownMenu::new("menu-sort")
                                .button(
                                    Button::new("menu-sort-button", "Sort")
                                        .size(ElementSize::Sm)
                                        .variant(ButtonVariant::Primary),
                                )
                                .child(
                                    DropdownMenuGroup::new().title("Order").child(
                                        DropdownMenuRadioGroup::new("Order")
                                            .value(self.sort.clone())
                                            .on_change(cx.listener(
                                                |this, sort: &SharedString, _, cx| {
                                                    this.sort = sort.clone();
                                                    cx.notify();
                                                },
                                            ))
                                            .child(DropdownMenuRadioItem::new(
                                                "newest",
                                                "Newest first",
                                            ))
                                            .child(DropdownMenuRadioItem::new(
                                                "oldest",
                                                "Oldest first",
                                            ))
                                            .child(DropdownMenuRadioItem::new("name", "By name")),
                                    ),
                                ),
                        )
                        .child(
                            DropdownMenu::new("menu-more")
                                .button(
                                    Button::new("menu-more-button", "More")
                                        .icon("⋯")
                                        .icon_only(true)
                                        .variant(ButtonVariant::Ghost),
                                )
                                .alignment(PopoverAlignment::End)
                                .menu_width(px(200.0))
                                .footer(Text::new("Version 0.7").color(TextColor::Secondary))
                                .child(DropdownMenuItem::new("Docs").href("https://astryx.design"))
                                .child(
                                    DropdownMenuSubMenu::new("Language")
                                        .presentation(DropdownMenuSubMenuPresentation::DrillIn)
                                        .child(
                                            DropdownMenuItem::new("English")
                                                .on_click(act("English")),
                                        )
                                        .child(
                                            DropdownMenuItem::new("Français")
                                                .on_click(act("Français")),
                                        ),
                                )
                                .child(
                                    DropdownMenuItem::new("Report an issue")
                                        .on_click(act("Report")),
                                ),
                        )
                        .child(
                            MoreMenu::new("menu-overflow")
                                .child(DropdownMenuItem::new("Rename").on_click(act("Rename")))
                                .child(DropdownMenuItem::new("Pin").on_click(act("Pin")))
                                .child(DropdownMenuDivider::new())
                                .child(
                                    DropdownMenuItem::new("Remove")
                                        .variant(DropdownMenuItemVariant::Destructive)
                                        .on_click(act("Remove")),
                                ),
                        ),
                )
                .child(
                    Text::new(SharedString::from(format!(
                        "Last action: {}. Columns: owner {}, size {}. Sort: {}.",
                        self.last_action,
                        if self.show_owner { "on" } else { "off" },
                        if self.show_size { "on" } else { "off" },
                        self.sort,
                    )))
                    .color(TextColor::Secondary),
                )
        });

        let delete_dialog = self.delete_dialog;
        let rename_dialog = self.rename_dialog;
        // Sets the delete dialog's state when `delete`, else the rename dialog's.
        let set_dialog = |delete: bool| {
            cx.listener(move |this, open: &bool, _, cx| {
                if delete {
                    this.delete_dialog = *open;
                } else {
                    this.rename_dialog = *open;
                }
                cx.notify();
            })
        };
        let dialog_actions = |delete: bool, label: &'static str, variant| {
            let (cancel, confirm) = (set_dialog(delete), set_dialog(delete));
            div()
                .flex()
                .justify_end()
                .gap_2()
                .child(
                    Button::new(SharedString::from(format!("cancel-{label}")), "Cancel")
                        .variant(ButtonVariant::Ghost)
                        .on_click(move |_, window, cx| cancel(&false, window, cx)),
                )
                .child(
                    Button::new(SharedString::from(format!("confirm-{label}")), label)
                        .variant(variant)
                        .on_click(move |_, window, cx| confirm(&false, window, cx)),
                )
        };
        // Astryx's dialog anatomy: a Layout with the header, the content and
        // a footer of actions.
        let dialog_layout = |header: DialogHeader, body: &'static str, footer: LayoutFooter| {
            Layout::new()
                .header(header)
                .content(LayoutContent::new().child(Text::new(body)))
                .footer(footer)
        };
        let opener = |id: &'static str, label: &'static str, delete: bool| {
            let open = set_dialog(delete);
            Button::new(id, label).on_click(move |_, window, cx| open(&true, window, cx))
        };
        let dialogs = shown.has("Dialog").then(|| {
            row()
                .child(
                    opener("open-delete", "Delete file", true).variant(ButtonVariant::Destructive),
                )
                .child(opener("open-rename", "Rename", false))
                .child(
                    Dialog::new("delete-dialog")
                        .open(delete_dialog)
                        .on_open_change(set_dialog(true))
                        .aria_label("Delete file?")
                        .child(dialog_layout(
                            DialogHeader::new("delete-header", "Delete file?")
                                .subtitle("report-final.pdf")
                                .on_open_change(set_dialog(true)),
                            "The file moves to the trash, where it stays for 30 days.",
                            LayoutFooter::new().child(dialog_actions(
                                true,
                                "Delete",
                                ButtonVariant::Destructive,
                            )),
                        )),
                )
                .child(
                    Dialog::new("rename-dialog")
                        .open(rename_dialog)
                        .purpose(DialogPurpose::Form)
                        .width(px(360.0))
                        .on_open_change(set_dialog(false))
                        .aria_label("Rename")
                        .child(dialog_layout(
                            DialogHeader::new("rename-header", "Rename")
                                .on_open_change(set_dialog(false))
                                .has_divider(true),
                            "Escape closes this one; a click outside does not.",
                            LayoutFooter::new().has_divider(true).child(dialog_actions(
                                false,
                                "Save",
                                ButtonVariant::Primary,
                            )),
                        )),
                )
        });
        let set_alert = || {
            cx.listener(|this, open: &bool, _, cx| {
                this.alert_open = *open;
                cx.notify();
            })
        };
        let open_alert = set_alert();
        let alerts = shown.has("AlertDialog").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    row()
                        .items_center()
                        .child(
                            Button::new("open-alert", "Delete project")
                                .variant(ButtonVariant::Destructive)
                                .on_click(move |_, window, cx| open_alert(&true, window, cx)),
                        )
                        .child(
                            Text::new(match self.alert_deletes {
                                0 => "Nothing deleted yet.".to_owned(),
                                n => format!("Deleted {n} time(s)."),
                            })
                            .color(TextColor::Secondary),
                        ),
                )
                .child(
                    AlertDialog::new(
                        "alert",
                        "Delete project?",
                        "Its files and history are removed. This cannot be undone.",
                        "Delete",
                    )
                    .open(self.alert_open)
                    .on_open_change(set_alert())
                    .on_action(cx.listener(|this, _, _, cx| {
                        this.alert_deletes += 1;
                        this.alert_open = false;
                        cx.notify();
                    })),
                )
                .child(
                    AlertDialog::new(
                        "alert-preview",
                        "Discard changes?",
                        "Your edits since the last save are lost.",
                        "Discard",
                    )
                    .cancel_label("Keep editing")
                    .open(true)
                    .inline(true),
                )
        });
        let commands = || {
            [
                SearchableItem::new("New file", "New file").group("File"),
                SearchableItem::new("Open file", "Open file").group("File"),
                SearchableItem::new("Go home", "Go home").group("Go to"),
                SearchableItem::new("Open settings", "Open settings")
                    .group("Go to")
                    .keywords(["preferences"]),
                SearchableItem::new("Change theme", "Change theme"),
            ]
        };
        let palettes = shown.has("CommandPalette").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    row()
                        .items_center()
                        .child(
                            Button::new("open-palette", "Search commands")
                                .variant(ButtonVariant::Secondary)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.palette_open = true;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Text::new(match &self.palette_ran {
                                None => "No command run yet.".to_owned(),
                                Some(command) => format!("Ran “{command}”."),
                            })
                            .color(TextColor::Secondary),
                        ),
                )
                .child(
                    CommandPalette::new("palette", commands())
                        .open(self.palette_open)
                        .on_value_change(cx.listener(|this, command: &SharedString, _, cx| {
                            this.palette_ran = Some(command.clone());
                            cx.notify();
                        }))
                        .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                            this.palette_open = *open;
                            cx.notify();
                        })),
                )
                .child(
                    CommandPalette::new("palette-preview", commands())
                        .open(true)
                        .inline(true)
                        .value("Open settings")
                        .width(px(420.0))
                        .render_item(|item, _, _, _| {
                            let keys = match item.id().as_ref() {
                                "New file" => Some("mod+n"),
                                "Open file" => Some("mod+o"),
                                _ => None,
                            };
                            div()
                                .flex()
                                .flex_1()
                                .items_center()
                                .justify_between()
                                .child(item.label().clone())
                                .children(keys.map(Kbd::new))
                        }),
                )
        });
        let open_host = |host: usize| {
            cx.listener(move |this, _, _, cx| {
                this.drawer_host = host;
                this.drawer_open = true;
                cx.notify();
            })
        };
        let set_drawer = || {
            cx.listener(|this, open: &bool, _, cx| {
                this.drawer_open = *open;
                cx.notify();
            })
        };
        let (name, region, status, uptime) = HOSTS[self.drawer_host];
        let lightboxes =
            shown.has("Lightbox").then(|| {
                row()
                    .children(PICTURES.iter().enumerate().map(|(i, (name, alt, svg))| {
                        Thumbnail::new(("lightbox-open", i))
                            .src(picture(svg))
                            .alt(*alt)
                            .label(*name)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.lightbox_index = i;
                                this.lightbox_open = true;
                                cx.notify();
                            }))
                    }))
                    .child(
                        Lightbox::new("lightbox")
                            .open(self.lightbox_open)
                            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                                this.lightbox_open = *open;
                                cx.notify();
                            }))
                            .index(self.lightbox_index)
                            .on_index_change(cx.listener(|this, index: &usize, _, cx| {
                                this.lightbox_index = *index;
                                cx.notify();
                            }))
                            .has_zoom(true)
                            .media(PICTURES.iter().zip(CAPTIONS).map(
                                |((_, alt, svg), caption)| {
                                    LightboxMedia::new(large_picture(svg), *alt).caption(caption)
                                },
                            )),
                    )
            });
        let drawers = shown.has("Drawer").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    row().children(HOSTS.iter().enumerate().map(|(i, (name, ..))| {
                        Button::new(("open-host", i), *name)
                            .variant(ButtonVariant::Secondary)
                            .on_click(open_host(i))
                    })),
                )
                .child(
                    row()
                        .child(
                            Switch::new("drawer-start", "From the start edge")
                                .checked(self.drawer_start)
                                .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                    this.drawer_start = *checked;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Switch::new("drawer-scrim", "Dim the page")
                                .checked(self.drawer_scrim)
                                .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                    this.drawer_scrim = *checked;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    Drawer::new("host-drawer", format!("Details: {name}"))
                        .open(self.drawer_open)
                        .on_open_change(set_drawer())
                        .side(if self.drawer_start {
                            DrawerSide::Start
                        } else {
                            DrawerSide::End
                        })
                        .has_scrim(self.drawer_scrim)
                        .child(
                            Layout::new()
                                .header(
                                    DrawerHeader::new("host-header", name)
                                        .subtitle(region)
                                        .on_open_change(set_drawer())
                                        .has_divider(true),
                                )
                                .content(
                                    LayoutContent::new().child(
                                        MetadataList::new("host-details")
                                            .item(MetadataListItem::new("Status").child(status))
                                            .item(MetadataListItem::new("Region").child(region))
                                            .item(MetadataListItem::new("Uptime").child(uptime)),
                                    ),
                                )
                                .footer(
                                    LayoutFooter::new().has_divider(true).child(
                                        row()
                                            .child(
                                                Button::new("host-restart", "Restart")
                                                    .variant(ButtonVariant::Secondary),
                                            )
                                            .child(Button::new("host-done", "Done").on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    this.drawer_open = false;
                                                    cx.notify();
                                                }),
                                            )),
                                    ),
                                ),
                        ),
                )
        });
        let set_sheet = |sheet: usize| {
            cx.listener(move |this, open: &bool, _, cx| {
                this.sheets[sheet] = *open;
                cx.notify();
            })
        };
        let show_sheet = |sheet: usize| {
            cx.listener(move |this, _, _, cx| {
                this.sheets[sheet] = true;
                cx.notify();
            })
        };
        let bottom_sheets = shown.has("BottomSheet").then(|| {
            let (place, leaves) = CROSSINGS[self.crossing];
            row()
                .child(
                    Button::new("open-crossings", "Choose a crossing")
                        .variant(ButtonVariant::Secondary)
                        .on_click(show_sheet(0)),
                )
                .child(
                    Button::new("open-notices", "Harbor notices")
                        .variant(ButtonVariant::Secondary)
                        .on_click(show_sheet(2)),
                )
                .child(
                    BottomSheet::new("crossings", "Choose a crossing")
                        .open(self.sheets[0])
                        .on_open_change(set_sheet(0))
                        .height(BottomSheetHeight::Hug)
                        .child(
                            VStack::new()
                                .gap(SpacingStep::S3)
                                .child(Heading::new(2, "Choose a crossing"))
                                .child(List::new("crossing-list").items(
                                    CROSSINGS.iter().enumerate().map(|(i, (place, leaves))| {
                                        ListItem::new(("crossing", i), *place)
                                            .description(*leaves)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.crossing = i;
                                                this.sheets[1] = true;
                                                cx.notify();
                                            }))
                                    }),
                                )),
                        ),
                )
                .child(
                    BottomSheet::new("crossing-confirm", "Book this crossing")
                        .open(self.sheets[1])
                        .on_open_change(set_sheet(1))
                        .height(BottomSheetHeight::Hug)
                        .child(
                            VStack::new()
                                .gap(SpacingStep::S3)
                                .child(Heading::new(2, format!("To {place}?")))
                                .child(Text::new(leaves))
                                .child(
                                    row()
                                        .child(
                                            Button::new("crossing-book", "Book")
                                                .variant(ButtonVariant::Primary)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.sheets = [false; 3];
                                                    cx.notify();
                                                })),
                                        )
                                        .child(Button::new("crossing-back", "Back").on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.sheets[1] = false;
                                                cx.notify();
                                            }),
                                        )),
                                ),
                        ),
                )
                .child(
                    BottomSheet::new("notices", "Harbor notices")
                        .open(self.sheets[2])
                        .on_open_change(set_sheet(2))
                        .height(BottomSheetHeight::Tall)
                        .snap_points([0.5, 0.2])
                        .child(
                            VStack::new()
                                .gap(SpacingStep::S3)
                                .child(Heading::new(2, "Harbor notices"))
                                .children((0..5).flat_map(|_| NOTICES).enumerate().map(
                                    |(i, notice)| {
                                        Text::new(format!("{}. {notice}", i + 1)).into_any_element()
                                    },
                                )),
                        ),
                )
        });
        let thumbnails = shown.has("Thumbnail").then(|| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    row()
                        .items_center()
                        .children(self.thumbnails.iter().map(|&i| {
                            let (name, alt, svg) = PICTURES[i];
                            Thumbnail::new(("thumbnail", i))
                                .src(picture(svg))
                                .alt(alt)
                                .label(name)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.thumbnail_opened = Some(name);
                                    cx.notify();
                                }))
                                .on_remove(cx.listener(move |this, _, _, cx| {
                                    this.thumbnails.retain(|&kept| kept != i);
                                    cx.notify();
                                }))
                        }))
                        .when(self.thumbnails.len() < PICTURES.len(), |this| {
                            this.child(
                                Button::new("thumbnails-restore", "Restore")
                                    .variant(ButtonVariant::Ghost)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.thumbnails = (0..PICTURES.len()).collect();
                                        cx.notify();
                                    })),
                            )
                        }),
                )
                .child(
                    Text::new(match self.thumbnail_opened {
                        Some(name) => format!("Opened {name}."),
                        None => "Click a picture to open it; hover it to remove it.".to_owned(),
                    })
                    .color(TextColor::Secondary),
                )
                .child(
                    row()
                        .items_center()
                        .child(
                            Thumbnail::new("thumbnail-uploading")
                                .src(picture(PICTURES[1].2))
                                .alt("Uploading")
                                .loading(true),
                        )
                        .child(Thumbnail::new("thumbnail-skeleton").loading(true))
                        .child(Thumbnail::new("thumbnail-empty").label("No preview"))
                        .child(
                            Thumbnail::new("thumbnail-always")
                                .src(picture(PICTURES[2].2))
                                .label("Pinned")
                                .show_remove_on(ThumbnailShowRemoveOn::Always)
                                .on_remove(|_, _, _| {}),
                        )
                        .child(
                            Thumbnail::new("thumbnail-disabled")
                                .src(picture(PICTURES[0].2))
                                .label("Disabled")
                                .disabled(true)
                                .show_remove_on(ThumbnailShowRemoveOn::Always)
                                .on_click(|_, _, _| {})
                                .on_remove(|_, _, _| {}),
                        ),
                )
        });
        let volume = self.slider_volume;
        let price_range = self.slider_range;
        let gain = self.slider_gain;
        let sliders = shown.has("Slider").then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(t.space.s4))
                .child(
                    Slider::new("gallery-volume", "Volume")
                        .description("Tooltip on hover, focus, or drag")
                        .value(volume)
                        .width(px(300.0))
                        .format_value(|v| SharedString::from(format!("{v:.0}%")))
                        .on_change(cx.listener(|this, next: &SliderValue, _, cx| {
                            this.slider_volume = next.end();
                            cx.notify();
                        })),
                )
                .child(
                    Slider::new("gallery-range", "Price range")
                        .value(price_range)
                        .min(0.0)
                        .max(100.0)
                        .step(5.0)
                        .min_steps_between_thumbs(2)
                        .value_display(SliderValueDisplay::Text)
                        .format_value(|v| SharedString::from(format!("${v:.0}")))
                        .marks([
                            SliderMark::new(0.0).label("$0"),
                            SliderMark::new(50.0).label("$50"),
                            SliderMark::new(100.0).label("$100"),
                        ])
                        .width(px(300.0))
                        .on_change(cx.listener(|this, next: &SliderValue, _, cx| {
                            this.slider_range = (next.start(), next.end());
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(t.space.s6))
                        .child(
                            Slider::new("gallery-gain", "Gain")
                                .vertical()
                                .value(gain)
                                .value_display(SliderValueDisplay::Text)
                                .marks([
                                    SliderMark::new(0.0).label("0"),
                                    SliderMark::new(50.0).label("50"),
                                    SliderMark::new(100.0).label("100"),
                                ])
                                .width(px(90.0))
                                .on_change(cx.listener(|this, next: &SliderValue, _, cx| {
                                    this.slider_gain = next.end();
                                    cx.notify();
                                })),
                        )
                        .child(
                            Slider::new("gallery-locked", "Output limit")
                                .value(75.0)
                                .disabled(true)
                                .disabled_message("Locked while sharing audio")
                                .value_display(SliderValueDisplay::Text)
                                .width(px(180.0)),
                        ),
                )
        });
        let resizables = shown.has("Resizable").then(|| {
            let pane = |region: &Resizable, state: ResizableState| {
                LayoutPanel::new()
                    .resizable(region)
                    .child(Text::new(format!("{:.0}px", state.size)).color(TextColor::Secondary))
            };
            let sidebar = Resizable::new("gallery-resize-sidebar", self.resize_sidebar)
                .min_size(120.0)
                .max_size(320.0)
                .collapsible(true)
                .on_change(cx.listener(|this, next: &ResizableState, _, cx| {
                    this.resize_sidebar = *next;
                    cx.notify();
                }));
            let inspector = Resizable::new("gallery-resize-inspector", self.resize_inspector)
                .min_size(80.0)
                .max_size(240.0)
                .snaps([80.0, 160.0, 240.0])
                .on_change(cx.listener(|this, next: &ResizableState, _, cx| {
                    this.resize_inspector = *next;
                    cx.notify();
                }));
            let console = Resizable::new("gallery-resize-console", self.resize_console)
                .min_size(40.0)
                .max_size(120.0)
                .on_change(cx.listener(|this, next: &ResizableState, _, cx| {
                    this.resize_console = *next;
                    cx.notify();
                }));
            div()
                .h(px(260.0))
                .rounded(px(t.radius.container))
                .border(px(t.size.border_width))
                .border_color(t.color.border.hsla())
                .bg(t.color.background_surface.hsla())
                .overflow_hidden()
                .flex()
                .child(pane(&sidebar, self.resize_sidebar))
                .child(ResizeHandle::new(&sidebar).has_divider(true))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div().flex_1().min_h_0().child(
                                LayoutContent::new()
                                    .child("Drag a handle, or Tab to one and use the arrows."),
                            ),
                        )
                        .child(
                            ResizeHandle::new(&console)
                                .direction(Axis::Vertical)
                                .reversed(true)
                                .has_divider(true)
                                .pill_placement(PillPlacement::Center),
                        )
                        .child(
                            div()
                                .flex_none()
                                .h(px(console.size()))
                                .p(px(t.space.s3))
                                .child(Text::new("Console").color(TextColor::Secondary)),
                        ),
                )
                .child(
                    ResizeHandle::new(&inspector)
                        .reversed(true)
                        .has_divider(true)
                        .always_visible(false),
                )
                .child(pane(&inspector, self.resize_inspector))
        });
        let nav_selected = self.nav_selected.clone();
        let nav_collapsed = self.nav_collapsed;
        let pick_nav = |key: &'static str| {
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.nav_selected = key.into();
                cx.notify();
            })
        };
        let side_navs = shown.has("SideNav").then(|| {
            div().flex().gap(px(t.space.s3)).child(
                div()
                    .h(px(340.0))
                    .rounded(px(t.radius.container))
                    .border(px(t.size.border_width))
                    .border_color(t.color.border.hsla())
                    .bg(t.color.background_surface.hsla())
                    .overflow_hidden()
                    .child(
                        SideNav::new("gallery-sidenav")
                            .resizable(true)
                            .collapsible(true)
                            .collapsed(nav_collapsed)
                            .on_collapsed_change(cx.listener(|this, collapsed: &bool, _, cx| {
                                this.nav_collapsed = *collapsed;
                                cx.notify();
                            }))
                            .header(
                                SideNavHeading::new("gallery-nav-head", self.workspace.clone())
                                    .superheading("Workspace")
                                    .menu(
                                        NavHeadingMenu::new("workspaces")
                                            .items(["Asterism", "Harbor"].map(|name| {
                                                NavHeadingMenuItem::new(name).on_click(cx.listener(
                                                    move |this, _: &ClickEvent, _, cx| {
                                                        this.workspace = name.into();
                                                        cx.notify();
                                                    },
                                                ))
                                            }))
                                            .child(Divider::horizontal())
                                            .item(
                                                NavHeadingMenuItem::new("Archive")
                                                    .description("No workspace in it")
                                                    .disabled(true),
                                            ),
                                    )
                                    .icon(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .size(px(24.0))
                                            .rounded(px(t.radius.element))
                                            .bg(t.color.accent.hsla())
                                            .text_color(t.color.on_accent.hsla())
                                            .child(self.workspace[..1].to_owned()),
                                    ),
                            )
                            .child(
                                SideNavSection::new("Main")
                                    .child(
                                        SideNavItem::new("nav-dash", "Dashboard")
                                            .icon_named("search")
                                            .selected(nav_selected == "dashboard")
                                            .on_click(pick_nav("dashboard")),
                                    )
                                    .child(
                                        SideNavItem::new("nav-projects", "Projects")
                                            .icon_named("info")
                                            .selected(nav_selected == "projects")
                                            .on_click(pick_nav("projects"))
                                            .end_content(Badge::new("3"))
                                            .child(
                                                SideNavItem::new("nav-alpha", "Alpha")
                                                    .selected(nav_selected == "alpha")
                                                    .on_click(pick_nav("alpha")),
                                            )
                                            .child(
                                                SideNavItem::new("nav-beta", "Beta")
                                                    .selected(nav_selected == "beta")
                                                    .on_click(pick_nav("beta")),
                                            ),
                                    )
                                    .child(
                                        SideNavItem::new("nav-done", "Archived")
                                            .icon_named("check")
                                            .disabled(true),
                                    ),
                            )
                            .footer_icon(
                                IconButton::new("nav-help", "Help", "?")
                                    .variant(ButtonVariant::Ghost),
                            ),
                    ),
            )
        });

        let top_navs = shown.has("TopNav").then(|| {
            let item = |id: &'static str, label: &'static str| {
                TopNavItem::new(id, label)
                    .selected(self.top_page == label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.top_page = label.into();
                        cx.notify();
                    }))
            };
            let bar = |nav: TopNav| {
                div()
                    .w(px(720.0))
                    .max_w_full()
                    .rounded(px(t.radius.container))
                    .border(px(t.size.border_width))
                    .border_color(t.color.border.hsla())
                    .bg(t.color.background_surface.hsla())
                    .child(nav)
            };
            let harbors = NavHeadingMenu::new("harbors").items(
                [("North harbor", "Ferries"), ("South harbor", "Containers")].map(
                    |(name, traffic)| {
                        NavHeadingMenuItem::new(name)
                            .description(traffic)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.top_harbor = name.into();
                                cx.notify();
                            }))
                    },
                ),
            );
            row()
                .child(bar(TopNav::new("gallery-topnav")
                    .heading(
                        TopNavHeading::new("gallery-topnav-heading")
                            .logo(NavIcon::new("✦"))
                            .heading(self.top_harbor.clone())
                            .menu(harbors),
                    )
                    .child(item("top-arrivals", "Arrivals"))
                    .child(item("top-departures", "Departures"))
                    .child(TopNavItem::new("top-tides", "Tides").disabled(true))
                    .end_content(
                        TopNavItem::new("top-search", "Search")
                            .icon_named("search")
                            .icon_only(true)
                            .on_click(|_, _, _| {}),
                    )
                    .end_content(Avatar::new("Ada Lovelace").size(AvatarSize::Sm))))
                .child(bar(TopNav::new("gallery-topnav-center")
                    .label("Fleet navigation")
                    .heading(
                        TopNavHeading::new("gallery-topnav-link")
                            .superheading("Harbor")
                            .heading("Fleet")
                            .heading_href("https://github.com/MaelTtt/gpui-asterism"),
                    )
                    .center_content(item("top-map", "Map").icon_named("search"))
                    .center_content(item("top-crew", "Crew"))
                    .end_content(
                        Button::new("top-invite", "Invite").size(ElementSize::Sm),
                    )))
                .child(bar(TopNav::new("gallery-topnav-menus")
                    .label("Port navigation")
                    .heading(
                        TopNavHeading::new("gallery-topnav-port")
                            .logo(NavIcon::new("✦"))
                            .heading("Port office"),
                    )
                    .child(
                        TopNavMenu::new("top-traffic", "Traffic").items([
                            TopNavMenuItem::new("Arrivals")
                                .description("Ships due today")
                                .icon_named("calendar")
                                .on_click(|_, _, _| {}),
                            TopNavMenuItem::new("Berths")
                                .description("What is free, and until when")
                                .icon_named("clock")
                                .on_click(|_, _, _| {}),
                        ]),
                    )
                    .child(
                        TopNavMegaMenu::new("top-services", "Services")
                            .child(
                                TopNavMegaMenuItem::new("top-pilotage", "Pilotage")
                                    .description("A pilot from the outer buoy")
                                    .icon_named("check")
                                    .on_click(|_, _, _| {}),
                            )
                            .child(
                                TopNavMegaMenuItem::new("top-repairs", "Repairs")
                                    .description("Two dry docks and a slipway")
                                    .icon_named("wrench")
                                    .on_click(|_, _, _| {}),
                            )
                            .child(
                                TopNavMegaMenuItem::new("top-customs", "Customs")
                                    .description("Declare cargo before landing")
                                    .icon_named("info")
                                    .on_click(|_, _, _| {}),
                            )
                            .featured(
                                TopNavMegaMenuFeaturedCard::new("top-notice", "Notices")
                                    .description("Works on the east quay until spring.")
                                    .link(
                                        "Read the notice",
                                        "https://github.com/MaelTtt/gpui-asterism",
                                    ),
                            ),
                    )
                    .child(item("top-tariffs", "Tariffs"))))
        });

        let app_shells = shown.has("AppShell").then(|| {
            let shell = |id: &'static str, breakpoint: AppShellBreakpoint| {
                let (gallery, page) = (cx.entity(), self.shell_page.clone());
                let shell = AppShell::new(id)
                    .breakpoint(breakpoint)
                    .content_padding(SpacingStep::S4)
                    .top_nav(move |_, _| {
                        TopNav::new(SharedString::from(format!("{id}-top")))
                            .heading(
                                TopNavHeading::new(SharedString::from(format!("{id}-top-heading")))
                                    .logo(NavIcon::new("✦"))
                                    .heading("Harbor"),
                            )
                            .child(
                                TopNavItem::new(SharedString::from(format!("{id}-docs")), "Docs")
                                    .href("https://github.com/MaelTtt/gpui-asterism"),
                            )
                            .end_content(Avatar::new("Ada Lovelace").size(AvatarSize::Sm))
                    })
                    .side_nav(move |_, _| {
                        let items = SHELL_PAGES.map(|name| {
                            let gallery = gallery.clone();
                            SideNavItem::new(SharedString::from(format!("{id}-{name}")), name)
                                .selected(page == name)
                                .on_click(move |_, _, cx| {
                                    gallery.update(cx, |this, cx| {
                                        this.shell_page = name.into();
                                        cx.notify();
                                    });
                                })
                        });
                        SideNav::new(SharedString::from(format!("{id}-nav"))).children(items)
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(t.space.s3))
                            .child(Heading::new(3, self.shell_page.clone()))
                            .children((1..=8).map(|berth| {
                                Card::new().child(Text::new(format!("Berth {berth}")))
                            })),
                    );
                div()
                    .w(px(560.0))
                    .max_w_full()
                    .h(px(320.0))
                    .border(px(t.size.border_width))
                    .border_color(t.color.border.hsla())
                    .overflow_hidden()
                    .child(shell)
            };
            row()
                .child(shell("shell-wide", AppShellBreakpoint::None))
                .child(shell("shell-narrow", AppShellBreakpoint::Xl2))
        });

        let tables = shown.has("Table").then(|| {
            let table_density = self.table_density;
            let table_sort = self.table_sort.clone();
            let table_selected = self.table_selected.clone();
            let selected_count = table_selected.len();
            let table_expanded = self.table_expanded.clone();
            let mut people = [
                (
                    "ada",
                    "Ada Lovelace",
                    "Engineer",
                    "Core",
                    98_u32,
                    TableRowStatus::Success,
                    "Published the first algorithm intended for the Analytical Engine.",
                ),
                (
                    "alan",
                    "Alan Turing",
                    "Researcher",
                    "Foundations",
                    94_u32,
                    TableRowStatus::Info,
                    "Formalized computation and the Entscheidungsproblem.",
                ),
                (
                    "grace",
                    "Grace Hopper",
                    "Architect",
                    "Compilers",
                    91_u32,
                    TableRowStatus::Accent,
                    "Pioneered machine-independent programming languages and COBOL.",
                ),
                (
                    "donald",
                    "Donald Knuth",
                    "Author",
                    "Algorithms",
                    89_u32,
                    TableRowStatus::Warning,
                    "Created TeX and The Art of Computer Programming.",
                ),
            ];
            for entry in table_sort.iter().rev() {
                let asc = entry.direction == TableSortDirection::Ascending;
                people.sort_by(|a, b| {
                    let ord = match entry.sort_key.as_ref() {
                        "name" => a.1.cmp(b.1),
                        "role" => a.2.cmp(b.2),
                        "score" => a.4.cmp(&b.4),
                        _ => std::cmp::Ordering::Equal,
                    };
                    if asc { ord } else { ord.reverse() }
                });
            }
            let table_rows: Vec<TableRow> = people
                .iter()
                .map(|(key, name, role, _team, score, status, bio)| {
                    let is_sel = table_selected.iter().any(|k| k == *key);
                    let is_exp = table_expanded.iter().any(|k| k == *key);
                    TableRow::new(*key)
                        .selected(is_sel)
                        .expanded(is_exp)
                        .status(*status)
                        .status_label(match status {
                            TableRowStatus::Success => "Verified",
                            TableRowStatus::Warning => "Needs review",
                            TableRowStatus::Info => "New",
                            _ => "Featured",
                        })
                        .label(*name)
                        .detail(Text::new(*bio).color(TextColor::Secondary))
                        .cells([
                            TableCell::text(*name),
                            TableCell::text(*role),
                            TableCell::text(format!("{score}")),
                        ])
                })
                .collect();
            let all_keys: Vec<SharedString> =
                people.iter().map(|p| SharedString::from(p.0)).collect();
            let column_settings = TableColumnSettings::new(
                [
                    TableColumnOption::new("name", "Name").always_visible(true),
                    TableColumnOption::new("role", "Role"),
                    TableColumnOption::new("score", "Score"),
                ],
                self.table_columns.clone(),
            );
            let column_toggles = column_settings
                .options()
                .iter()
                .map(|option| {
                    let key = option.key.clone();
                    Checkbox::new(
                        SharedString::from(format!("tbl-col-{key}")),
                        option.label.clone(),
                    )
                    .size(ControlSize::Sm)
                    .checked(column_settings.is_active(&key))
                    .disabled(!column_settings.is_toggleable(&key))
                    .on_change({
                        let next = column_settings.toggled(&key);
                        cx.listener(move |this, _, _, cx| {
                            this.table_columns = next.clone();
                            cx.notify();
                        })
                    })
                })
                .collect::<Vec<_>>();
            let file =
                |key: &'static str, name: &'static str, kind: &'static str, size: &'static str| {
                    TableRow::new(key).label(name).cells([
                        TableCell::text(name),
                        TableCell::text(kind),
                        TableCell::text(size),
                    ])
                };
            let tree_table = Card::new().child(
                Table::new("gallery-table-tree")
                    .density(TableDensity::Compact)
                    .hover(true)
                    .tree_row_click(true)
                    .expanded_tree_rows(self.tree_expanded.clone())
                    .on_toggle_tree_row(cx.listener(
                        |this, (key, open): &(SharedString, bool), _, cx| {
                            this.tree_expanded.retain(|k| k != key);
                            if *open {
                                this.tree_expanded.push(key.clone());
                            }
                            cx.notify();
                        },
                    ))
                    .on_expand_all_tree_rows(cx.listener(|this, next: &[SharedString], _, cx| {
                        this.tree_expanded = next.to_vec();
                        cx.notify();
                    }))
                    .columns([
                        TableColumn::new("name", "Name"),
                        TableColumn::new("kind", "Kind"),
                        TableColumn::new("size", "Size").align(TableColumnAlign::End),
                    ])
                    .rows([
                        file("src", "src", "Folder", "3 items").sub_rows([
                            file("components", "components", "Folder", "2 items").sub_rows([
                                file("button", "Button.rs", "Rust", "3 KB"),
                                file("table", "Table.rs", "Rust", "96 KB"),
                            ]),
                            file("lib", "lib.rs", "Rust", "2 KB"),
                        ]),
                        file("docs", "docs", "Folder", "1 item").sub_rows([file(
                            "readme",
                            "README.md",
                            "Markdown",
                            "4 KB",
                        )]),
                        file("cargo", "Cargo.toml", "TOML", "1 KB"),
                    ]),
            );
            let events = [
                ("Deploy", "web", "2 min ago"),
                ("Build", "api", "8 min ago"),
                ("Review", "docs", "21 min ago"),
                ("Deploy", "api", "1 h ago"),
                ("Rollback", "web", "2 h ago"),
                ("Build", "web", "3 h ago"),
                ("Review", "api", "5 h ago"),
                ("Deploy", "docs", "1 day ago"),
                ("Build", "docs", "2 days ago"),
            ];
            let load_more_table = Card::new().child(
                Table::new("gallery-table-load-more")
                    .density(TableDensity::Compact)
                    .columns([
                        TableColumn::new("event", "Event"),
                        TableColumn::new("service", "Service"),
                        TableColumn::new("when", "When").align(TableColumnAlign::End),
                    ])
                    .rows(events.iter().take(self.load_shown).enumerate().map(
                        |(i, (event, service, when))| {
                            TableRow::new(SharedString::from(format!("event-{i}"))).cells([
                                TableCell::text(*event),
                                TableCell::text(*service),
                                TableCell::text(*when),
                            ])
                        },
                    ))
                    .has_more(self.load_shown < events.len())
                    .loading_more(self.load_busy)
                    .on_load_more(cx.listener(|this, _, window, cx| {
                        // A stand-in for a request: the next batch arrives later.
                        this.load_busy = true;
                        cx.notify();
                        cx.spawn_in(window, async move |this, cx| {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(700))
                                .await;
                            let _ = this.update(cx, |this, cx| {
                                this.load_shown += 3;
                                this.load_busy = false;
                                cx.notify();
                            });
                        })
                        .detach();
                    })),
            );
            let paged_table = Card::new().child(
                Table::new("gallery-table-paged")
                    .density(TableDensity::Compact)
                    .columns([
                        TableColumn::new("event", "Event"),
                        TableColumn::new("service", "Service"),
                        TableColumn::new("when", "When").align(TableColumnAlign::End),
                    ])
                    .rows(
                        paginate(&events, self.events_page, 3)
                            .iter()
                            .enumerate()
                            .map(|(i, (event, service, when))| {
                                let key = (self.events_page - 1) * 3 + i;
                                TableRow::new(SharedString::from(format!("event-{key}"))).cells([
                                    TableCell::text(*event),
                                    TableCell::text(*service),
                                    TableCell::text(*when),
                                ])
                            }),
                    )
                    .row_index_start((self.events_page - 1) * 3 + 1)
                    .row_count(events.len() + 1)
                    .pagination(
                        TablePagination::new(self.events_page)
                            .total_items(events.len())
                            .page_size(3)
                            .variant(TablePaginationVariant::Count)
                            .align(TablePaginationAlign::End)
                            .on_change(cx.listener(|this, page: &usize, _, cx| {
                                this.events_page = *page;
                                cx.notify();
                            })),
                    ),
            );
            let resize_table = Card::new().child(
                Table::new("gallery-table-resize")
                    .density(TableDensity::Compact)
                    .dividers(TableDividers::Grid)
                    .columns([
                        TableColumn::new("service", "Service")
                            .width(ColumnWidth::proportional_min(1.0, 100.0)),
                        TableColumn::new("owner", "Owner"),
                        TableColumn::new("region", "Region").resizable(false),
                        TableColumn::new("uptime", "Uptime").align(TableColumnAlign::End),
                    ])
                    .rows(
                        [
                            ("web", "Frontend", "iad", "99.98%"),
                            ("api", "Platform", "sjc", "99.95%"),
                            ("docs", "Developer relations", "fra", "99.99%"),
                        ]
                        .map(|(service, owner, region, uptime)| {
                            TableRow::new(service).cells([service, owner, region, uptime])
                        }),
                    )
                    .column_widths(self.column_widths.clone())
                    .on_column_resize_end(cx.listener(
                        |this, updates: &[(SharedString, f32)], _, cx| {
                            for (key, width) in updates {
                                match this.column_widths.iter_mut().find(|(k, _)| k == key) {
                                    Some(entry) => entry.1 = *width,
                                    None => this.column_widths.push((key.clone(), *width)),
                                }
                            }
                            cx.notify();
                        },
                    )),
            );
            let sticky_table = div().max_w(px(420.0)).child(
                Card::new().child(
                    Table::new("gallery-table-sticky")
                        .striped(true)
                        .hover(true)
                        .columns([
                            TableColumn::new("host", "Host").width(ColumnWidth::pixel(120.0)),
                            TableColumn::new("cpu", "CPU").width(ColumnWidth::pixel(110.0)),
                            TableColumn::new("memory", "Memory").width(ColumnWidth::pixel(110.0)),
                            TableColumn::new("disk", "Disk").width(ColumnWidth::pixel(110.0)),
                            TableColumn::new("status", "Status").width(ColumnWidth::pixel(100.0)),
                        ])
                        .rows(
                            [
                                ("web-1", "42%", "6.1 GB", "120 GB", "Healthy"),
                                ("web-2", "77%", "7.4 GB", "98 GB", "Busy"),
                                ("db-1", "31%", "28 GB", "1.2 TB", "Healthy"),
                            ]
                            .map(
                                |(host, cpu, memory, disk, status)| {
                                    TableRow::new(host).cells([host, cpu, memory, disk, status])
                                },
                            ),
                        )
                        .sticky_start_columns(["host"])
                        .sticky_end_columns(["status"]),
                ),
            );
            let crew = [
                ("ada", "Ada Lovelace", "Engineer", 98_u32, "Core"),
                ("alan", "Alan Turing", "Researcher", 94, "Research"),
                ("grace", "Grace Hopper", "Architect", 91, "Core"),
                ("edsger", "Edsger Dijkstra", "Researcher", 90, "Research"),
                ("barbara", "Barbara Liskov", "Engineer", 93, "Core"),
            ];
            // Ten thousand rows, of which only those in view are built.
            let orders_table = Card::new().child(
                ScrollableArea::new("table-orders-scroll", "Orders")
                    .height(px(240.0))
                    .child(
                        Table::new("gallery-table-orders")
                            .accessibility_label("Ten thousand orders")
                            .striped(true)
                            .hover(true)
                            .columns([
                                TableColumn::new("order", "Order"),
                                TableColumn::new("status", "Status"),
                                TableColumn::new("total", "Total").align(TableColumnAlign::End),
                            ])
                            .virtual_rows(10_000, |index, _, _| {
                                TableRow::new(index.to_string()).cells([
                                    format!("Order {}", index + 1),
                                    "Ready to ship".to_owned(),
                                    format!("${}", index * 37 % 1000),
                                ])
                            }),
                    ),
            );
            let grouped_table = div()
                .flex()
                .flex_col()
                .gap(px(t.space.s2))
                .child(row().children(column_toggles))
                .child(
                    Card::new().child(
                        Table::new("gallery-table-grouped")
                            .active_columns(column_settings.active_keys().to_vec())
                            .collapsed_groups(self.table_collapsed.clone())
                            .on_toggle_group(cx.listener(|this, group: &SharedString, _, cx| {
                                if let Some(i) =
                                    this.table_collapsed.iter().position(|g| g == group)
                                {
                                    this.table_collapsed.remove(i);
                                } else {
                                    this.table_collapsed.push(group.clone());
                                }
                                cx.notify();
                            }))
                            .columns([
                                TableColumn::new("name", "Name"),
                                TableColumn::new("role", "Role"),
                                TableColumn::new("score", "Score").align(TableColumnAlign::End),
                            ])
                            .rows(crew.iter().map(|(key, name, role, score, team)| {
                                TableRow::new(*key).group(*team).cells([
                                    TableCell::text(*name),
                                    TableCell::text(*role),
                                    TableCell::text(format!("{score}")),
                                ])
                            })),
                    ),
                );
            let orders = [
                ("o1", "Ada Lovelace", 1500.0, "paid", "Paid"),
                ("o2", "Alan Turing", 320.0, "pending", "Pending"),
                ("o3", "Grace Hopper", 2750.0, "paid", "Paid"),
                ("o4", "Edsger Dijkstra", 90.0, "refunded", "Refunded"),
            ];
            let filter_of = |key: &str| {
                self.table_filters
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, v)| v.clone())
            };
            let (name_filter, amount_filter, status_filter) =
                (filter_of("name"), filter_of("amount"), filter_of("status"));
            let filtered_table = div()
                .flex()
                .flex_col()
                .gap(px(t.space.s2))
                .child(
                    row().child(
                        SegmentedControl::new("tbl-filter-variant", "Filter placement")
                            .size(ElementSize::Sm)
                            .value(match self.filter_variant {
                                TableFilterVariant::Popover => "popover",
                                TableFilterVariant::Inline => "inline",
                                TableFilterVariant::InlineCompact => "inline-compact",
                            })
                            .item(SegmentedControlItem::new("popover", "Popover"))
                            .item(SegmentedControlItem::new("inline", "Inline"))
                            .item(SegmentedControlItem::new(
                                "inline-compact",
                                "Inline compact",
                            ))
                            .on_change(cx.listener(|this, v: &SharedString, _, cx| {
                                this.filter_variant = match v.as_ref() {
                                    "inline" => TableFilterVariant::Inline,
                                    "inline-compact" => TableFilterVariant::InlineCompact,
                                    _ => TableFilterVariant::Popover,
                                };
                                cx.notify();
                            })),
                    ),
                )
                .child(
                    Card::new().child(
                        Table::new("gallery-table-filtered")
                            .filter_variant(self.filter_variant)
                            .filters(self.table_filters.clone())
                            .on_filter_change(cx.listener(
                                |this,
                                 (key, next): &(SharedString, Option<TableFilterValue>),
                                 _,
                                 cx| {
                                    this.table_filters.retain(|(k, _)| k != key);
                                    if let Some(next) = next {
                                        this.table_filters.push((key.clone(), next.clone()));
                                    }
                                    cx.notify();
                                },
                            ))
                            .columns([
                                TableColumn::new("name", "Customer").filter(TableFilter::text()),
                                TableColumn::new("amount", "Min amount")
                                    .align(TableColumnAlign::End)
                                    .filter(TableFilter::integer().min(0.0)),
                                TableColumn::new("status", "Status").filter(TableFilter::choices(
                                    [
                                        ("paid", "Paid"),
                                        ("pending", "Pending"),
                                        ("refunded", "Refunded"),
                                    ],
                                )),
                            ])
                            .rows(
                                orders
                                    .iter()
                                    .filter(|(_, name, amount, status, _)| {
                                        let name_ok = match &name_filter {
                                            Some(TableFilterValue::Text(s)) => {
                                                name.to_lowercase().contains(&s.to_lowercase())
                                            }
                                            _ => true,
                                        };
                                        let amount_ok = match &amount_filter {
                                            Some(TableFilterValue::Number(min)) => amount >= min,
                                            _ => true,
                                        };
                                        let status_ok = match &status_filter {
                                            Some(TableFilterValue::Choices(chosen)) => {
                                                chosen.iter().any(|s| s.as_ref() == *status)
                                            }
                                            _ => true,
                                        };
                                        name_ok && amount_ok && status_ok
                                    })
                                    .map(|(key, name, amount, _, label)| {
                                        TableRow::new(*key).cells([
                                            TableCell::text(*name),
                                            TableCell::text(format!("{amount:.0}")),
                                            TableCell::text(*label),
                                        ])
                                    }),
                            ),
                    ),
                );
            div()
                .flex()
                .flex_col()
                .gap(px(t.space.s4))
                .w_full()
                .child(
                    row().child(
                        SegmentedControl::new("tbl-density", "Table density")
                            .size(ElementSize::Sm)
                            .value(match table_density {
                                TableDensity::Compact => "compact",
                                TableDensity::Balanced => "balanced",
                                TableDensity::Spacious => "spacious",
                            })
                            .item(SegmentedControlItem::new("compact", "Compact"))
                            .item(SegmentedControlItem::new("balanced", "Balanced"))
                            .item(SegmentedControlItem::new("spacious", "Spacious"))
                            .on_change(cx.listener(|this, v: &SharedString, _, cx| {
                                this.table_density = match v.as_ref() {
                                    "compact" => TableDensity::Compact,
                                    "spacious" => TableDensity::Spacious,
                                    _ => TableDensity::Balanced,
                                };
                                cx.notify();
                            })),
                    ),
                )
                .child(
                    Card::new()
                        .child(
                            TableSelectionToolbar::new("gallery-bulk", selected_count)
                                .dividers([SectionDivider::Bottom])
                                .start(
                                    Button::new("bulk-archive", "Archive")
                                        .variant(ButtonVariant::Ghost),
                                )
                                .start(
                                    Button::new("bulk-export", "Export")
                                        .variant(ButtonVariant::Ghost),
                                )
                                .on_clear(cx.listener(|this, _, _, cx| {
                                    this.table_selected.clear();
                                    cx.notify();
                                })),
                        )
                        .child(
                            Table::new("gallery-table")
                                .density(table_density)
                                .striped(true)
                                .hover(true)
                                .selectable(true)
                                .expandable(true)
                                .multi_sort(true)
                                .sort(table_sort)
                                .on_sort_change(cx.listener(
                                    |this, next: &[TableSortEntry], _, cx| {
                                        this.table_sort = next.to_vec();
                                        cx.notify();
                                    },
                                ))
                                .on_select_row(cx.listener(
                                    |this, (key, next): &(SharedString, bool), _, cx| {
                                        if *next {
                                            if !this.table_selected.contains(key) {
                                                this.table_selected.push(key.clone());
                                            }
                                        } else {
                                            this.table_selected.retain(|k| k != key);
                                        }
                                        cx.notify();
                                    },
                                ))
                                .on_select_all(cx.listener(move |this, next_all: &bool, _, cx| {
                                    if *next_all {
                                        this.table_selected = all_keys.clone();
                                    } else {
                                        this.table_selected.clear();
                                    }
                                    cx.notify();
                                }))
                                .animated_layout(true)
                                .on_toggle_expand(cx.listener(
                                    |this, (key, next): &(SharedString, bool), _, cx| {
                                        if *next {
                                            if !this.table_expanded.contains(key) {
                                                this.table_expanded.push(key.clone());
                                            }
                                        } else {
                                            this.table_expanded.retain(|k| k != key);
                                        }
                                        cx.notify();
                                    },
                                ))
                                .columns([
                                    TableColumn::new("name", "Name")
                                        .width(ColumnWidth::proportional_min(2.0, 140.0))
                                        .sortable(true),
                                    TableColumn::new("role", "Role")
                                        .width(ColumnWidth::proportional_min(1.0, 100.0))
                                        .sortable(true),
                                    TableColumn::new("score", "Score")
                                        .width(ColumnWidth::pixel(96.0))
                                        .align(TableColumnAlign::End)
                                        .sortable(true),
                                ])
                                .rows(table_rows),
                        ),
                )
                .child(grouped_table)
                .child(tree_table)
                .child(load_more_table)
                .child(paged_table)
                .child(resize_table)
                .child(sticky_table)
                .child(filtered_table)
                .child(orders_table)
                .child(
                    Table::new("gallery-table-children")
                        .density(TableDensity::Compact)
                        .dividers(TableDividers::Grid)
                        .header(
                            TableHeader::new().row(TableRow::new("h").header_row(true).cells([
                                TableHeaderCell::text("Quarter"),
                                TableHeaderCell::text("Revenue"),
                                TableHeaderCell::text("Net"),
                            ])),
                        )
                        .body(TableBody::new().rows([
                            TableRow::new("q1").cells([
                                TableCell::text("Q1"),
                                TableCell::text("$120k"),
                                TableCell::text("$40k"),
                            ]),
                            TableRow::new("q2").cells([
                                TableCell::text("Q2"),
                                TableCell::text("$145k"),
                                TableCell::text("$57k"),
                            ]),
                        ]))
                        .footer(TableFooter::new().row(TableRow::new("tot").cells([
                            TableCell::text("Total"),
                            TableCell::text("$265k"),
                            TableCell::text("$97k"),
                        ]))),
                )
        });
        let demos = vec![
            Demo::new(
                "Button",
                "Variants, sizes, icons, loading and children.",
                buttons,
            ),
            Demo::new(
                "ButtonGroup",
                "Related actions joined into one control; arrow keys move between them.",
                button_groups,
            ),
            Demo::new(
                "ToggleButton",
                "Buttons that stay pressed, alone or as a single or multiple choice.",
                toggle_buttons,
            ),
            Demo::new("Badge", "Status and decorative colors.", badges),
            Demo::new(
                "Token",
                "Removable, clickable and link tokens in every color and size.",
                tokens,
            ),
            Demo::new(
                "StatusDot",
                "Statuses, a pulse for activity, and a tooltip on hover.",
                status_dots,
            ),
            Demo::new(
                "FieldStatus",
                "A field's message, attached under a control or detached with an icon.",
                field_statuses,
            ),
            Demo::new(
                "Icon",
                "The theme's icons by their meaning, or an SVG of your own.",
                icons,
            ),
            Demo::new(
                "NavIcon",
                "An accent circle for a navigation header's icon.",
                nav_icons,
            ),
            Demo::new(
                "Breadcrumbs",
                "The trail to the current page; links underline on hover.",
                breadcrumbs,
            ),
            Demo::new(
                "Stepper",
                "Progress through a flow; click a step to go there. Too narrow for its labels, it collapses to the current step with previous and next buttons.",
                steppers,
            ),
            Demo::new(
                "Citation",
                "Sources as numbered badges or titled chips; linked ones open their URL.",
                citations,
            ),
            Demo::new(
                "Link",
                "URLs, actions, underlines, external and disabled links.",
                links,
            ),
            Demo::new(
                "Kbd",
                "Keyboard shortcuts; modifiers follow the platform.",
                shortcuts,
            ),
            Demo::new(
                "Blockquote",
                "Quotations beside a rule, with an attribution.",
                quotes,
            ),
            Demo::new(
                "Code",
                "Code in running text: primary, secondary, inherited size.",
                codes,
            ),
            Demo::new(
                "CodeBlock",
                "Read-only JSON or Rust in syntax colors, to select or copy; a title, line numbers and marked lines.",
                code_blocks,
            ),
            Demo::new(
                "Markdown",
                "A Markdown source in the theme's type and components: lists, tasks, tables, code and citations, whole or as it streams in.",
                markdown,
            ),
            Demo::new(
                "EmptyState",
                "What a view shows with nothing in it; default and compact.",
                empty_states,
            ),
            Demo::new(
                "Center",
                "Content centered on both axes or one, with spacing-step padding.",
                centers,
            ),
            Demo::new(
                "AspectRatio",
                "Boxes as wide as their container and as tall as a ratio.",
                ratios,
            ),
            Demo::new(
                "Carousel",
                "A row that scrolls sideways by its buttons, a swipe, Shift and the wheel, or the arrow keys; one snaps to its cards, one goes around.",
                carousels,
            ),
            Demo::new(
                "OverflowList",
                "A row that folds what does not fit into a menu; drag the slider to change its room.",
                overflow_lists,
            ),
            Demo::new(
                "Overlay",
                "Content over media on a scrim: always, on hover or focus, or as a strip; drawn for the scrim's surface.",
                overlays,
            ),
            Demo::new(
                "Avatar",
                "Initials, icon, sizes, shapes, status and groups; hover for the name.",
                avatars,
            ),
            Demo::new(
                "ChatMessageList",
                "A conversation: bubbles by sender, in groups, with names, times, delivery status and the tools called; press the calls to list them.",
                chat,
            ),
            Demo::new(
                "ChatComposer",
                "Where a message is written: @ and / open menus, Enter sends, and the button then stops the answer; files in a drawer, and a flat one with a warning.",
                composer,
            ),
            Demo::new(
                "ChatLayout",
                "A whole conversation over its composer: it follows new messages until you scroll up, and a button then leads back and tells of new ones.",
                chat_layout,
            ),
            Demo::new(
                "CommentPin",
                "The avatar-first anchor of a comment thread or a group; click the first to highlight it.",
                comment_pins,
            ),
            Demo::new(
                "Switch and Checkbox",
                "Controlled; click or use Tab and Space.",
                controls,
            ),
            Demo::new(
                "Banner",
                "Statuses, actions, dismissal and collapsible details.",
                banners,
            ),
            Demo::new(
                "Toast",
                "Notifications in the window's corner: info hides itself, errors stay; hover or focus holds the timer, F6 reaches the newest.",
                toasts,
            ),
            Demo::new(
                "Popover",
                "Click a trigger or press Enter; Escape closes.",
                popovers,
            ),
            Demo::new(
                "Selector",
                "Controlled dropdown field; arrows, typeahead, search and clear.",
                selectors,
            ),
            Demo::new(
                "ComplexSelector",
                "A selector's field over a popup of your own; here a berth to pick on either quay.",
                complex_selectors,
            ),
            Demo::new(
                "MultiSelector",
                "Pick any number of options; the list stays open, and the selected ones come first the next time it opens.",
                multi_selectors,
            ),
            Demo::new(
                "DropdownMenu",
                "Click a trigger or press Down; arrows, Home, End and letters move. The three dots are a MoreMenu.",
                menus,
            ),
            Demo::new(
                "ContextMenu",
                "Right-click the card for a menu at the pointer, or press Shift-F10 or the Menu key from the button inside.",
                context_menus,
            ),
            Demo::new(
                "Tooltip",
                "Rest the pointer on a trigger, or Tab to it.",
                tooltips,
            ),
            Demo::new(
                "HoverCard",
                "Richer content on hover or focus; the pointer can move onto the card.",
                hover_cards,
            ),
            Demo::new(
                "Outline",
                "A table of contents that follows the article's scroll; click a heading to jump to it.",
                outlines,
            ),
            Demo::new(
                "Dialog",
                "Modal; focus stays inside until it closes.",
                dialogs,
            ),
            Demo::new(
                "AlertDialog",
                "A confirmation: Cancel takes focus, Escape cancels, the backdrop does not; and an inline preview.",
                alerts,
            ),
            Demo::new(
                "CommandPalette",
                "Type to filter, arrows to move, Enter to run; and an inline preview with a chosen command and shortcuts.",
                palettes,
            ),
            Demo::new(
                "Lightbox",
                "Click a picture to see it whole. Double-click to zoom in there, drag to move it, and use the arrow keys for the next one.",
                lightboxes,
            ),
            Demo::new(
                "Drawer",
                "An inspector panel: pick a host to see its details. From either edge, with or without a scrim.",
                drawers,
            ),
            Demo::new(
                "BottomSheet",
                "Panels that rise from the bottom of the window. Pull one down by the bar at its top to close it. The notices also rest at half the window, or with only their top showing, and picking a crossing opens a second sheet over the first.",
                bottom_sheets,
            ),
            Demo::new(
                "AppShell",
                "Navigation above and beside content that scrolls. In a window under 1536 pixels wide, the second one's navigation folds into a drawer that a button in its bar opens.",
                app_shells,
            ),
            Demo::new(
                "TopNav",
                "A bar across the top: a heading that links or opens a menu, items, and actions at the end. Rest the pointer on North harbor or press it to pick another; Traffic opens a list and Services a panel under the whole bar.",
                top_navs,
            ),
            Demo::new(
                "SideNav",
                "Collapsible navigation sidebar with sections, nesting and icon rail.",
                side_navs,
            ),
            Demo::new(
                "Table",
                "Sortable, selectable, expandable data table in a Card plus a children-mode summary.",
                tables,
            ),
            Demo::new(
                "Thumbnail",
                "Image attachments: open on click, remove on hover or focus; uploading, loading, empty and disabled.",
                thumbnails,
            ),
            Demo::new(
                "Typography",
                "Text roles, headings and color roles.",
                typography,
            ),
            Demo::new("RadioList", "Controlled; one option of several.", radios),
            Demo::new(
                "CheckboxList",
                "Controlled; any number of options, a press anywhere on a row toggles it.",
                checkbox_lists,
            ),
            Demo::new(
                "SegmentedControl",
                "Controlled; the selection slides between segments.",
                segmented,
            ),
            Demo::new(
                "List",
                "Rows with content, selection, dividers and numbers.",
                lists,
            ),
            Demo::new(
                "TreeList",
                "Nested rows with guide lines; arrows move between rows, expand and collapse them.",
                trees,
            ),
            Demo::new(
                "TabList",
                "Controlled; arrows move between tabs, Enter picks; too many tabs scroll; in a card the labels can start on its content line.",
                tabs,
            ),
            Demo::new(
                "TextInput",
                "Controlled; labels, statuses, sizes, masking, clear and start icon.",
                inputs,
            ),
            Demo::new(
                "Typeahead",
                "Type to search, arrows to move, Enter to pick; the value shows as a token, which a press or Enter edits and Backspace clears.",
                typeaheads,
            ),
            Demo::new(
                "PowerSearch",
                "Type a field (\"crew\") and Enter to give it a value, or a value (\"late\") to pick its filter from the list; press a token to edit it, Backspace to take the last one off.",
                power_searches,
            ),
            Demo::new(
                "Tokenizer",
                "Type to search and Enter to add; each item is a token, on as many lines as they take, on one until the field has focus, or on one that scrolls in a group.",
                tokenizers,
            ),
            Demo::new(
                "TransferList",
                "Move options across with their buttons, search both lists, and put the chosen ones in order by their handles.",
                transfer_lists,
            ),
            Demo::new(
                "TransferListSelector",
                "A TransferList in a field's popup; changes wait for Apply, or are made as you go.",
                transfer_list_selectors,
            ),
            Demo::new(
                "FileInput",
                "Press to open the system's file dialog, or drop files on the dashed area; files of the wrong type or size are left out and named under the field.",
                file_inputs,
            ),
            Demo::new(
                "FormLayout",
                "Labels beside their fields in a shared column, or fields stacked and in rows; markers only where a field differs from the form's default.",
                forms,
            ),
            Demo::new(
                "InputGroup",
                "An input joined with text and button addons; the group's size, status and disabled state carry to its members.",
                input_groups,
            ),
            Demo::new(
                "ScrollableArea",
                "A viewport that scrolls its padded content; it takes keyboard focus, and arrow, Page, Home and End keys, only while its content overflows.",
                scrollable_areas,
            ),
            Demo::new(
                "MetadataList",
                "Labeled values beside or above their labels, in one column, several or a wrapping row; past its limit a toggle shows the rest.",
                metadata_lists,
            ),
            Demo::new(
                "NumberInput",
                "Controlled; commits on Enter or blur, steppers, units, clear and statuses.",
                numbers,
            ),
            Demo::new(
                "Calendar",
                "Controlled; a weekday with week numbers, and a stay across two months within a shortest and longest range.",
                calendars,
            ),
            Demo::new(
                "DateInput",
                "Controlled; reads typed dates the locale's way, with a calendar in a popover, bounds, constraints, formats and statuses.",
                date_inputs,
            ),
            Demo::new(
                "DateRangeInput",
                "Controlled; a range picked from a calendar in a popover, with presets, shortest and longest ranges, and statuses.",
                date_range_inputs,
            ),
            Demo::new(
                "TimeInput",
                "Controlled; reads typed times the locale's way, with arrow-key steps, bounds, 12 or 24 hours, seconds and statuses.",
                time_inputs,
            ),
            Demo::new(
                "DateTimeInput",
                "Controlled; a typed date with a calendar beside a typed time with preset times, wrapping when narrow, with bounds and statuses.",
                date_time_inputs,
            ),
            Demo::new(
                "Pagination",
                "Controlled; page numbers with a page-size selector, count, page box, dots and cursor pages.",
                pagination,
            ),
            Demo::new(
                "TextArea",
                "Controlled; rows, counter, statuses and sizes.",
                areas,
            ),
            Demo::new(
                "ProgressBar",
                "Determinate with marks, variants, indeterminate and disabled.",
                progress,
            ),
            Demo::new(
                "Slider",
                "Single, range, marks, vertical and disabled sliders.",
                sliders,
            ),
            Demo::new(
                "Timer",
                "Time since mount or since an operation began, as compact units or a stopwatch clock; it redraws only when its text changes.",
                timers,
            ),
            Demo::new(
                "Timestamp",
                "Relative, absolute and machine formats in a zone; relative ones and configured lines show a card with copyable lines on hover or focus.",
                timestamps,
            ),
            Demo::new(
                "Spinner",
                "Sizes, shades and a label; slower under reduced motion.",
                spinners,
            ),
            Demo::new(
                "Resizable",
                "Panels sized by a handle: drag, arrows, Home/End, Enter or double-click to collapse, snap points.",
                resizables,
            ),
            Demo::new("Card", "Variants and elevation.", cards),
            Demo::new(
                "ClickableCard",
                "One target: click, Enter or Space; a nested button keeps its own click.",
                clickable_cards,
            ),
            Demo::new(
                "SelectableCard",
                "Toggles on a click, Space or Enter; a selected card shows its ring.",
                selectable_cards,
            ),
            Demo::new(
                "SelectableCardGroup",
                "One choice moved by the arrow keys, one that clears when chosen again, or several toggled on their own; a disabled card cannot be chosen.",
                card_groups,
            ),
            Demo::new(
                "Section and Toolbar",
                "Sections bleed to their card's edges; toolbar lanes, arrow keys between controls.",
                sections,
            ),
            Demo::new(
                "Layout",
                "Header, panels, content and footer, inset by their container.",
                layouts,
            ),
            Demo::new(
                "Divider",
                "Subtle, strong, labelled and vertical.",
                dividers,
            ),
            Demo::new(
                "Stack",
                "Gaps, alignment, and items that fill the rest.",
                stacks,
            ),
            Demo::new(
                "Grid",
                "Responsive columns that reflow, and items spanning rows and columns.",
                grids,
            ),
            Demo::new(
                "Skeleton",
                "Placeholders pulsing in turn while content loads.",
                skeletons,
            ),
            Demo::new(
                "Collapsible",
                "A group keeping one item open, and a standalone item.",
                collapsibles,
            ),
        ];
        self.site(demos, window, cx)
    }
}

/// The files the ChatComposer example attaches.
const COMPOSER_FILES: [&str; 2] = ["nightly.log", "retry.rs"];

/// The AppShell examples' pages.
const SHELL_PAGES: [&str; 3] = ["Arrivals", "Departures", "Crew"];

/// The ChatLayout example's first messages, and what answers the next ones.
const CONVERSATION: [(ChatMessageSender, &str); 6] = [
    (ChatMessageSender::User, "Why did the nightly build fail?"),
    (
        ChatMessageSender::Assistant,
        "One test timed out. It waits on the real network, and the runner was slow.",
    ),
    (ChatMessageSender::User, "Has that happened before?"),
    (
        ChatMessageSender::Assistant,
        "Three times this month, each time on the same runner.",
    ),
    (ChatMessageSender::User, "What do you suggest?"),
    (
        ChatMessageSender::Assistant,
        "Give the test a fake clock, so that it never waits for real time.",
    ),
];
const CONVERSATION_ANSWER: &str =
    "This is an example, so every answer is the same. Scroll up before the next one comes.";

/// The BottomSheet example's crossings: where to, and when.
const CROSSINGS: [(&str, &str); 3] = [
    ("Gull Island", "Leaves at 9:20, 35 minutes"),
    ("The lighthouse", "Leaves at 10:05, 50 minutes"),
    ("South shore", "Leaves at 11:40, 1 hour 10"),
];

/// Its harbor notices, shown several times over so that they scroll.
const NOTICES: [&str; 4] = [
    "Berth 12 is closed for repairs until Friday.",
    "Strong wind from the west this evening: double your lines.",
    "The fuel dock opens an hour later on Sunday.",
    "Dredging in the north channel: keep to the green buoys.",
];

/// The Drawer example's hosts: name, region, status and uptime.
const HOSTS: [(&str, &str, &str, &str); 3] = [
    ("web-01", "us-east-1", "Healthy", "12 days"),
    ("web-02", "eu-west-1", "Degraded", "3 hours"),
    ("db-01", "us-east-1", "Healthy", "41 days"),
];

/// The Thumbnail example's pictures: a name, what each shows, and SVG.
const PICTURES: [(&str, &str, &str); 3] = [
    (
        "dunes.svg",
        "Dunes under a setting sun",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128"><defs><linearGradient id="s" x2="0" y2="1"><stop offset="0" stop-color="#f6a35c"/><stop offset="1" stop-color="#f3d9a4"/></linearGradient></defs><rect width="128" height="128" fill="url(#s)"/><circle cx="84" cy="56" r="18" fill="#fff3c4"/><path d="M0 88q36-26 72-6t56-8v54H0z" fill="#d9874a"/><path d="M0 104q44-22 84 0t44-6v30H0z" fill="#b9663a"/></svg>"##,
    ),
    (
        "lake.svg",
        "Mountains over a still lake",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128"><defs><linearGradient id="s" x2="0" y2="1"><stop offset="0" stop-color="#7cb7f0"/><stop offset="1" stop-color="#d7ecff"/></linearGradient></defs><rect width="128" height="128" fill="url(#s)"/><path d="M0 84l30-38 22 24 24-36 52 50z" fill="#5b6f8a"/><path d="M60 46l16-12 10 14-8-4z" fill="#ffffff"/><rect y="84" width="128" height="44" fill="#3d7fb8"/><path d="M14 98h30M70 108h36M30 118h24" stroke="#9cc9ee" stroke-width="2"/></svg>"##,
    ),
    (
        "forest.svg",
        "Pines on a green hill",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128"><rect width="128" height="128" fill="#cfe8c9"/><path d="M0 96q64-40 128 0v32H0z" fill="#5e9b55"/><path d="M28 92l14-40 14 40z" fill="#2f5d34"/><path d="M58 84l12-34 12 34z" fill="#3a6f3d"/><path d="M86 94l14-44 14 44z" fill="#2f5d34"/></svg>"##,
    ),
];

/// A row of the PowerSearch example.
struct Voyage {
    ship: &'static str,
    status: &'static str,
    crew: i64,
    has_cargo: bool,
}

const VOYAGES: [Voyage; 5] = [
    Voyage::new("Northern Light", "sea", 24, true),
    Voyage::new("Albatross", "port", 9, false),
    Voyage::new("Morning Star", "sea", 12, false),
    Voyage::new("Northwind", "late", 31, true),
    Voyage::new("Kittiwake", "port", 6, true),
];

impl Voyage {
    const fn new(ship: &'static str, status: &'static str, crew: i64, has_cargo: bool) -> Self {
        Self {
            ship,
            status,
            crew,
            has_cargo,
        }
    }

    fn matches(&self, filter: &PowerSearchFilter) -> bool {
        use PowerSearchValue as Value;
        match (filter.operator.as_ref(), &filter.value) {
            ("contains", Value::String(text)) => {
                self.ship.to_lowercase().contains(&text.to_lowercase())
            }
            ("is", Value::String(text)) => self.ship.eq_ignore_ascii_case(text),
            ("is", Value::Enum(status)) => self.status == status.as_ref(),
            ("is_not", Value::Enum(status)) => self.status != status.as_ref(),
            ("is_any_of", Value::EnumList(any)) => any.iter().any(|s| s == self.status),
            ("is_none_of", Value::EnumList(none)) => none.iter().all(|s| s != self.status),
            ("over", Value::Integer(crew)) => self.crew > *crew,
            ("under", Value::Integer(crew)) => self.crew < *crew,
            ("is_true", _) => self.has_cargo,
            ("is_false", _) => !self.has_cargo,
            _ => true,
        }
    }
}

/// The Lightbox example's captions, one for each of the [`PICTURES`].
const CAPTIONS: [&str; 3] = [
    "Dunes under a setting sun",
    "The lake an hour after dawn. The wind had not come up yet, so the whole ridge stood in the \
     water, upside down, until a single boat crossed it and the picture took ten minutes to come \
     back together.",
    "Pines on a green hill, from the north path",
];

/// A [`picture`] with pixels enough to fill a window.
fn large_picture(svg: &str) -> std::sync::Arc<Image> {
    picture(&svg.replacen("<svg ", "<svg width=\"1200\" height=\"1200\" ", 1))
}

/// A picture of the Thumbnail example, from its SVG.
fn picture(svg: &str) -> std::sync::Arc<Image> {
    std::sync::Arc::new(Image::from_bytes(ImageFormat::Svg, svg.as_bytes().to_vec()))
}
