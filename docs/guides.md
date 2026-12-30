# Guides

Short recipes for a desktop app. Each one is a whole view: put it in the
`main` of the [README](../README.md#usage) in place of `Hello`. The tests
compile every one of them.

- [Lay out an app with a sidebar](#lay-out-an-app-with-a-sidebar)
- [Lay out a workspace of several panes](#lay-out-a-workspace-of-several-panes)
- [Adapt a page to its own width](#adapt-a-page-to-its-own-width)
- [Ask before deleting, and say it is done](#ask-before-deleting-and-say-it-is-done)
- [Make a settings dialog](#make-a-settings-dialog)
- [Check a form](#check-a-form)
- [Load data without freezing the window](#load-data-without-freezing-the-window)
- [Show thousands of rows](#show-thousands-of-rows)
- [Scroll part of a view](#scroll-part-of-a-view)
- [Keep a long conversation fast](#keep-a-long-conversation-fast)
- [Filter a table](#filter-a-table)
- [Open a command palette with a shortcut](#open-a-command-palette-with-a-shortcut)
- [Add menus and a title bar](#add-menus-and-a-title-bar)
- [Remember the light or dark mode](#remember-the-light-or-dark-mode)
- [Which component for...](#which-component-for)
- [Test a view](#test-a-view)

One idea runs through all of them: your view holds the state, and components
draw it. A field shows the `value` you give it and tells you the next one in
`on_change`; store it, call `cx.notify()`, and the view is drawn again.

An id names a part within the closest parent that has an id itself, such as a
`ChatMessage` or a `div().id(..)`. Short ones do: every message can have its
own `"avatar"` and `"time"`, and a menu's button can take the menu's id. Rows
built in a loop need one each, such as `("row", index)`.

If a `gap` seems to do nothing, the `div()` lacks `.flex()`: without it,
children are only stacked, as in CSS.

## Lay out an app with a sidebar

`AppShell` fills the window: navigation on the side, your page beside it,
which scrolls. On a narrow window the sidebar folds into a menu by itself.

```rust,no_run
use gpui_asterism::*;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Inbox,
    Settings,
}

struct MyApp {
    page: Page,
}

impl Render for MyApp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (view, page) = (cx.entity(), self.page);
        let shell = AppShell::new("app")
            .content_padding(SpacingStep::S6)
            .side_nav(move |_, _| {
                let link = |target: Page, id: &'static str, label: &'static str| {
                    let view = view.clone();
                    SideNavItem::new(id, label)
                        .selected(page == target)
                        .on_click(move |_, _, cx| {
                            view.update(cx, |app, cx| {
                                app.page = target;
                                cx.notify();
                            });
                        })
                };
                SideNav::new("nav")
                    .child(link(Page::Inbox, "inbox", "Inbox"))
                    .child(link(Page::Settings, "settings", "Settings"))
            })
            .child(Heading::new(
                1,
                match page {
                    Page::Inbox => "Inbox",
                    Page::Settings => "Settings",
                },
            ));
        div().size_full().asterism_page(cx).child(shell)
    }
}
```

## Lay out a workspace of several panes

`Layout` puts a `LayoutPanel` at its start or end and `LayoutContent` in the
middle. Each scrolls on its own. A `ResizeHandle` beside the panel resizes it;
keep its `ResizableState` in the view. `AppShell` is for a page with
navigation, `Layout` for panes side by side.

Rows in the sidebar are `ListItem`s. With `on_click`, one has a hover color, a
focus ring, Enter and Space, and a role for screen readers. A plain `div` with
an `on_click` has none of these.

```rust,no_run
use gpui_asterism::*;

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Inbox,
    Drafts,
    Archive,
}

struct Workspace {
    section: Section,
    sidebar: ResizableState,
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let region = Resizable::new("sidebar", self.sidebar)
            .min_size(150.0)
            .max_size(360.0)
            .on_change(cx.listener(|this, next: &ResizableState, _, cx| {
                this.sidebar = *next;
                cx.notify();
            }));
        let row = |id: &'static str, label: &'static str, section: Section, icon: IconName| {
            let view = view.clone();
            ListItem::new(id, label)
                .start_content(Icon::new(icon).size(IconSize::Sm))
                .selected(self.section == section)
                .on_click(move |_, _, cx| {
                    view.update(cx, |workspace, cx| {
                        workspace.section = section;
                        cx.notify();
                    });
                })
        };
        div().size_full().asterism_page(cx).child(
            Layout::new()
                .start(
                    div()
                        .flex()
                        .child(
                            LayoutPanel::new()
                                .resizable(&region)
                                .label("Pages")
                                .padding(SpacingStep::S3)
                                .child(
                                    List::new("sections").items([
                                        row("inbox", "Inbox", Section::Inbox, IconName::Menu)
                                            .description("3 unread")
                                            .end_content(
                                                Badge::new("3").variant(BadgeVariant::Info),
                                            ),
                                        row("drafts", "Drafts", Section::Drafts, IconName::Copy)
                                            .description("Saved for later"),
                                        row(
                                            "archive",
                                            "Archive",
                                            Section::Archive,
                                            IconName::Clock,
                                        ),
                                    ]),
                                ),
                        )
                        .child(
                            ResizeHandle::new(&region)
                                .has_divider(true)
                                .label("Resize sidebar"),
                        ),
                )
                .content(
                    LayoutContent::new()
                        .label("Messages")
                        .padding(SpacingStep::S6)
                        .child(Heading::new(1, "Inbox"))
                        .children((1..=30).map(|n| {
                            Text::new(format!("Message {n}")).color(TextColor::Secondary)
                        })),
                )
                .end(
                    LayoutPanel::new()
                        .width(px(240.0))
                        .has_divider(true)
                        .label("Details")
                        .padding(SpacingStep::S4)
                        .child(Heading::new(2, "Details"))
                        .children((1..=20).map(|n| {
                            Text::new(format!("Detail {n}")).color(TextColor::Secondary)
                        })),
                ),
        )
    }
}
```

## Adapt a page to its own width

`container_query` gives its content the size it has on screen, as a CSS
container query does. It fills its container, so give that one a size. Its
content is only as large as it needs, unless you make it fill too:

```rust
use gpui_asterism::*;

fn page() -> impl IntoElement {
    div().size_full().child(container_query(|size, _, _| {
        let narrow = size.width < px(640.0);
        Stack::new()
            .size_full()
            .direction(if narrow { Axis::Vertical } else { Axis::Horizontal })
            .gap(SpacingStep::S4)
            .child(Text::new("The list"))
            .child(Text::new("What is chosen in it"))
    }))
}
```

In a view, clone `cx.entity()` into it, and call `update` on that to reach the
view's state and `cx.listener`.

## Ask before deleting, and say it is done

The dialog shows while `open` is true. `show_toast` works from anywhere in
the app; its messages appear in the one `ToastViewport` of the window.

```rust,no_run
use gpui_asterism::*;

struct Files {
    is_asking: bool,
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .asterism_page(cx)
            .flex()
            .flex_col()
            .items_start()
            .p_4()
            .child(
                Button::new("delete", "Delete file").on_click(cx.listener(|this, _, _, cx| {
                    this.is_asking = true;
                    cx.notify();
                })),
            )
            .child(
                AlertDialog::new("sure", "Delete file?", "This cannot be undone.", "Delete")
                    .open(self.is_asking)
                    .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                        this.is_asking = *open;
                        cx.notify();
                    }))
                    .on_action(cx.listener(|this, _, _, cx| {
                        this.is_asking = false;
                        show_toast(ToastOptions::new("File deleted"), cx);
                        cx.notify();
                    })),
            )
            .child(ToastViewport::new())
    }
}
```

## Make a settings dialog

A settings dialog is a `Dialog` around a `Layout`: a `DialogHeader` as the
Layout's header, a `LayoutPanel` of pages at the start, and a `LayoutContent`
that scrolls by itself. The header and pages stay put while the content
scrolls. Because the header is inside the Layout, name the dialog with
`aria_label`.

The dialog stops at 75% of the window, or at `max_height` when given. Give the
body no fixed height and leave the content scrollable, as it is by default.

```rust,no_run
use gpui_asterism::*;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    General,
    Account,
    Privacy,
}

struct Settings {
    open: bool,
    page: Page,
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let nav = |id: &'static str, label: &'static str, page: Page| {
            let view = view.clone();
            ListItem::new(id, label)
                .selected(self.page == page)
                .on_click(move |_, _, cx| {
                    view.update(cx, |settings, cx| {
                        settings.page = page;
                        cx.notify();
                    });
                })
        };
        let title = match self.page {
            Page::General => "General",
            Page::Account => "Account",
            Page::Privacy => "Privacy",
        };
        div()
            .size_full()
            .asterism_page(cx)
            .flex()
            .flex_col()
            .items_start()
            .p_4()
            .child(
                Button::new("settings-open", "Settings").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.open = true;
                        cx.notify();
                    },
                )),
            )
            .child(
                Dialog::new("settings")
                    .open(self.open)
                    .aria_label("Settings")
                    .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                        this.open = *open;
                        cx.notify();
                    }))
                    .child(
                        Layout::new()
                            .header(
                                DialogHeader::new("settings-header", "Settings")
                                    .has_divider(true)
                                    .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                                        this.open = *open;
                                        cx.notify();
                                    })),
                            )
                            .start(
                                LayoutPanel::new()
                                    .width(px(140.0))
                                    .has_divider(true)
                                    .label("Settings pages")
                                    .child(List::new("settings-pages").items([
                                        nav("general", "General", Page::General),
                                        nav("account", "Account", Page::Account),
                                        nav("privacy", "Privacy", Page::Privacy),
                                    ])),
                            )
                            .content(
                                LayoutContent::new()
                                    .label("Settings content")
                                    .padding(SpacingStep::S4)
                                    .child(Heading::new(2, title))
                                    .children((1..=30).map(|n| {
                                        Text::new(format!("Setting {n}"))
                                            .color(TextColor::Secondary)
                                    })),
                            ),
                    ),
            )
    }
}
```

## Check a form

Give a field a `status` to show an error under it. Here errors wait for the
first press on Save, and go away as the text gets right.

```rust,no_run
use gpui_asterism::{prelude::FluentBuilder as _, *};

#[derive(Default)]
struct SignUp {
    name: SharedString,
    email: SharedString,
    was_sent: bool,
}

impl Render for SignUp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_missing = self.was_sent && self.name.trim().is_empty();
        let is_wrong = self.was_sent && !self.email.contains('@');
        div()
            .size_full()
            .asterism_page(cx)
            .flex()
            .flex_col()
            .p_4()
            .gap_4()
            .child(
                FormLayout::new("sign-up")
                    .child(
                        TextInput::new("name", "Name")
                            .value(self.name.clone())
                            .when(is_missing, |field| {
                                field.status(InputStatus::error("Enter your name"))
                            })
                            .on_change(cx.listener(|this, text: &SharedString, _, cx| {
                                this.name = text.clone();
                                cx.notify();
                            })),
                    )
                    .child(
                        TextInput::new("email", "Email")
                            .value(self.email.clone())
                            .when(is_wrong, |field| {
                                field.status(InputStatus::error("An address has an @"))
                            })
                            .on_change(cx.listener(|this, text: &SharedString, _, cx| {
                                this.email = text.clone();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                // In a row of its own, the button is as wide as its text.
                div().flex().child(
                    Button::new("save", "Save")
                        .variant(ButtonVariant::Primary)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.was_sent = true;
                            if !this.name.trim().is_empty() && this.email.contains('@') {
                                println!("save {} <{}>", this.name, this.email);
                            }
                            cx.notify();
                        })),
                ),
            )
    }
}
```

## Load data without freezing the window

Anything slow (a file, a database, the network) goes in
`cx.background_spawn`, on another thread. The outer task waits for it and
updates the view. If the view goes away first, the update does nothing.

```rust,no_run
use gpui_asterism::*;

enum Notes {
    Loading,
    Loaded(Vec<String>),
    Failed(String),
}

struct Library {
    notes: Notes,
}

impl Library {
    fn new(cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_spawn(async { std::fs::read_to_string("notes.txt") })
                .await;
            this.update(cx, |this, cx| {
                this.notes = match read {
                    Ok(text) => Notes::Loaded(text.lines().map(String::from).collect()),
                    Err(error) => Notes::Failed(error.to_string()),
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            notes: Notes::Loading,
        }
    }
}

impl Render for Library {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.notes {
            Notes::Loading => Spinner::new("loading").into_any_element(),
            Notes::Failed(why) => {
                Banner::new("failed", BannerStatus::Error, format!("Not loaded: {why}"))
                    .into_any_element()
            }
            Notes::Loaded(notes) if notes.is_empty() => {
                EmptyState::new("No notes yet").into_any_element()
            }
            Notes::Loaded(notes) => List::new("notes")
                .items(
                    notes
                        .iter()
                        .enumerate()
                        .map(|(index, note)| ListItem::new(index, note.clone())),
                )
                .into_any_element(),
        };
        div().size_full().asterism_page(cx).p_4().child(content)
    }
}
```

Open it with `cx.new(|cx| Library::new(cx))`.

## Show thousands of rows

`virtual_items` builds only the rows in view, so ten thousand cost what
twenty do. `Table::virtual_rows` does the same for a table. The list needs a
parent that scrolls, and every row the same height.

```rust,no_run
use gpui_asterism::*;

struct People {
    names: std::rc::Rc<Vec<SharedString>>,
    scroll: ScrollHandle,
}

impl Render for People {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let names = self.names.clone();
        div().size_full().asterism_page(cx).child(
            div()
                .id("people")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .contain_scroll(&self.scroll)
                .child(
                    List::new("names").virtual_items(names.len(), move |index, _, _| {
                        ListItem::new(index, names[index].clone())
                    }),
                ),
        )
    }
}
```

## Scroll part of a view

`ScrollableArea` fills what is left of a flex column with `flex_1().min_h_0()`.
Its label names it for screen readers. Give it a `ScrollHandle` through
`scroll_handle` to scroll it from code.

Prefer it to a `div` with `overflow_y_scroll()`: it also scrolls from the
keyboard, with a focus ring, and draws a scrollbar that can be dragged.

```rust,no_run
use gpui_asterism::*;

struct BuildLog {
    scroll: ScrollHandle,
}

impl Render for BuildLog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.tokens();
        div()
            .size_full()
            .flex()
            .flex_col()
            .asterism_page(cx)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .p(px(t.space.s4))
                    .child(Heading::new(2, "Build log"))
                    .child(
                        Button::new("to-end", "Scroll to end").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.scroll.scroll_to_bottom();
                                cx.notify();
                            },
                        )),
                    ),
            )
            .child(
                ScrollableArea::new("log-scroll", "Build log")
                    .flex_1()
                    .min_h_0()
                    .scroll_handle(&self.scroll)
                    .padding(SpacingStep::S4)
                    .children((1..=40).map(|n| Text::new(format!("Line {n}")))),
            )
    }
}
```

## Keep a long conversation fast

A `ChatMessageList` draws every message in each frame, which a long
conversation feels while an answer is written. `virtual_messages` builds only
those in view, whatever their heights. Each needs an id that stays its own
when older messages are added before it.

```rust,no_run
use gpui_asterism::*;

struct Message {
    id: u64,
    sender: ChatMessageSender,
    text: SharedString,
}

struct Conversation {
    messages: std::rc::Rc<Vec<Message>>,
    is_writing: bool,
}

impl Render for Conversation {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (messages, is_writing) = (self.messages.clone(), self.is_writing);
        let ids: Vec<_> = messages.iter().map(|message| message.id).collect();
        ChatLayout::new("chat", ChatComposer::new("composer")).child(
            ChatMessageList::new("messages")
                .streaming(is_writing)
                .virtual_messages(ids, move |index, _, _| {
                    let message = &messages[index];
                    let is_last = index + 1 == messages.len();
                    ChatMessage::new(message.id, message.sender).child(
                        Markdown::new("text", message.text.clone())
                            .streaming(is_writing && is_last),
                    )
                }),
        )
    }
}
```

What a message keeps to itself, such as an opened `Collapsible`, is lost once
it is well out of view. Hold it in your view if it should last.

## Filter a table

`PowerSearch` builds the filters and hands them to you. Matching them with
your data stays in your code, where it can also become a database query.

```rust,no_run
use gpui_asterism::*;

struct Ship {
    name: &'static str,
    is_at_sea: bool,
}

impl Ship {
    fn matches(&self, filter: &PowerSearchFilter) -> bool {
        match (&*filter.field, &filter.value) {
            ("name", PowerSearchValue::String(text)) => {
                self.name.to_lowercase().contains(&text.to_lowercase())
            }
            ("at_sea", _) => self.is_at_sea == (&*filter.operator == "is_true"),
            _ => true,
        }
    }
}

struct Fleet {
    ships: Vec<Ship>,
    filters: Vec<PowerSearchFilter>,
}

impl Render for Fleet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown: Vec<_> = self
            .ships
            .iter()
            .filter(|ship| self.filters.iter().all(|filter| ship.matches(filter)))
            .collect();
        let contains = PowerSearchOperator::new("contains", "contains", PowerSearchInput::string());
        div()
            .size_full()
            .asterism_page(cx)
            .flex()
            .flex_col()
            .p_4()
            .gap_4()
            .child(
                PowerSearch::new(
                    "search",
                    [
                        PowerSearchField::new("name", "Name", [contains]),
                        PowerSearchField::boolean("at_sea", "At sea"),
                    ],
                )
                .filters(self.filters.clone())
                .result_count(shown.len())
                .on_change(cx.listener(|this, change: &PowerSearchChange, _, cx| {
                    this.filters.clone_from(&change.filters);
                    cx.notify();
                })),
            )
            .child(
                Table::new("fleet")
                    .columns([
                        TableColumn::new("name", "Name"),
                        TableColumn::new("where", "Where"),
                    ])
                    .rows(shown.into_iter().map(|ship| {
                        let place = if ship.is_at_sea { "At sea" } else { "In port" };
                        TableRow::new(ship.name).cells([ship.name, place])
                    })),
            )
    }
}
```

## Open a command palette with a shortcut

An action is a named command. A shortcut sends it, and the view that has
focus, or one around it, handles it. `mod` is Command on macOS and Control
elsewhere.

When a window opens, nothing has focus, so a view's `on_action` would not run
until something in it is clicked. Give the view a `FocusHandle`, attach it with
`track_focus`, and focus it as the window opens, as below. A command for the
whole app goes in `cx.on_action` instead, which runs wherever focus is:
[`examples/desktop`](../crates/gpui-asterism/examples/desktop/main.rs) has
both.

```rust,no_run
use gpui_asterism::*;

actions!(my_app, [OpenPalette]);

struct Workspace {
    is_open: bool,
    focus: FocusHandle,
}

impl Workspace {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let open = shortcut("mod+k", OpenPalette, cx);
        cx.bind_keys([open]);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            is_open: false,
            focus,
        }
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .asterism_page(cx)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &OpenPalette, _, cx| {
                this.is_open = true;
                cx.notify();
            }))
            .child(
                CommandPalette::new(
                    "commands",
                    [
                        SearchableItem::new("light", "Light mode"),
                        SearchableItem::new("dark", "Dark mode").keywords(["night"]),
                    ],
                )
                .open(self.is_open)
                .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                    this.is_open = *open;
                    cx.notify();
                }))
                .on_value_change(|command, _, cx| match &**command {
                    "light" => Theme::set_mode(Mode::Light, cx),
                    "dark" => Theme::set_mode(Mode::Dark, cx),
                    _ => {}
                }),
            )
    }
}
```

Open it with `cx.new(|cx| Workspace::new(window, cx))`. As in Astryx, no
command is picked until an arrow key moves to it: type, Down, Enter. Add
`.highlight_first(true)` to the palette and Enter picks the first result
right away.

## Add menus and a title bar

The [`desktop` example](../crates/gpui-asterism/examples/desktop/main.rs) is a
small notes app with all of it: a title bar that matches the system's, menus
(at the top of the screen on macOS, in the window elsewhere), shortcuts,
several windows, and a window that opens where it was left.

```sh
cargo run -p gpui-asterism --example desktop
```

## Remember the light or dark mode

The theme follows the system until you set a mode. Write it down when it
changes, and set it again after `init`, before the first window opens.

```rust,no_run
use std::{fs, path::PathBuf};

use gpui_asterism::*;

/// An app would use its configuration directory.
fn file() -> PathBuf {
    std::env::temp_dir().join("my-app-mode.txt")
}

fn keep_mode(cx: &mut App) {
    match fs::read_to_string(file()).as_deref() {
        Ok("dark") => Theme::set_mode(Mode::Dark, cx),
        Ok("light") => Theme::set_mode(Mode::Light, cx),
        _ => {}
    }
    cx.observe_global::<Theme>(|cx| {
        let mode = match (cx.theme().follows_system(), cx.theme().mode()) {
            (true, _) => "system",
            (false, Mode::Dark) => "dark",
            (false, Mode::Light) => "light",
        };
        if let Err(error) = fs::write(file(), mode) {
            eprintln!("the mode was not saved: {error}");
        }
    })
    .detach();
}

fn main() {
    gpui_asterism::application().run(|cx| {
        gpui_asterism::init(cx);
        keep_mode(cx);
        // Open your window here.
    });
}
```

[Theming](theming.md) has the rest: other themes, and your own.

## Which component for...

| What you are building | Use |
| --- | --- |
| Segmented tabs that switch a pane | `SegmentedControl`: a row of segments on a neutral track, with arrow keys and radio roles. For underlined tabs, use `TabList`. |
| A row that can be clicked | `ListItem` with `on_click`, or `href` for a link. It hovers, takes focus, and runs on Enter or Space. |
| A card that is one button | `ClickableCard`: a click anywhere, Enter or Space runs it. Controls inside keep their own clicks. |
| A file's diff | `CodeBlock::diff(true)` with `.language(..)`, `.title(..)`, `.end_content(..)` and `.collapsible(true)`. Code keeps its syntax colors on tinted lines, and `.line_numbers(true)` gives one column of line numbers, not old and new. |
| Tool calls in a chat | `ChatToolCalls` with a `ChatToolCall` each: one call on a row, or several behind the latest. |
| Colored log lines | `CodeBlock` with a `CodeLanguage` of your own: its parser returns the ranges and the `CodeTokenKind` each gets, in the theme's syntax colors. |

## Test a view

Tests draw a real window without a screen, and find buttons and fields by
the names people and screen readers get. Turn the harness on for tests only:

```toml
[dev-dependencies]
gpui-asterism = { git = "https://github.com/MaelTtt/gpui-asterism", features = ["test-support"] }
```

```rust,ignore
use gpui_asterism::{base::Root, gpui, test::TestQueryExt as _, *};

#[gpui::test]
fn a_press_counts(cx: &mut TestAppContext) {
    cx.update(gpui_asterism::init);
    let counter = cx.update(|cx| cx.new(|_| Counter { count: 0 }));
    let shown = counter.clone();
    let (_, cx) = cx.add_window_view(|window, cx| Root::new(shown, window, cx));
    let button = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.find_by_label("Add one").bounds().center()
    });
    cx.simulate_click(button, Modifiers::default());
    assert_eq!(counter.read_with(cx, |counter, _| counter.count), 1);
}
```
