//! The gallery view: every component, for the gallery app and its headless
//! screenshots (`cargo xtask shot`), laid out like Astryx's website.

mod demos;
mod site;
mod templates;
mod themes;

use std::path::PathBuf;

use gpui_asterism::{tokens::custom::ThemeFile, *};

use demos::EXAMPLES;
use site::Demo;
pub use site::Page;
pub use templates::Template;
use themes::ThemeEditor;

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
        let shown = self.shown_demos();
        let demos = EXAMPLES
            .iter()
            .map(|example| {
                let element = shown.has(example.title).then(|| (example.draw)(self, cx));
                Demo::new(example.title, example.description, element)
            })
            .collect();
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

/// A picture of the Thumbnail example, from its SVG.
fn picture(svg: &str) -> std::sync::Arc<Image> {
    std::sync::Arc::new(Image::from_bytes(ImageFormat::Svg, svg.as_bytes().to_vec()))
}
