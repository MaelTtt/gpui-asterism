//! A static mock-up: how Zeron's window would look made of our components.
//! The texts are those of the screenshots in its repository.

use gpui_asterism::{
    prelude::FluentBuilder as _,
    tokens::{Color, Tokens},
    *,
};

use super::icons;

const SIDEBAR: f32 = 272.0;
const CHANGES: f32 = 512.0;

const ASKED: &str = "Clients can send about twice the limit if they time it around a window \
boundary. Find out why and fix it.";

const FOUND: &str = "Found it. `estimate()` weights the previous window by \
`Math.floor(1 - into)`, and that is `0` the moment a new window starts. One millisecond after the \
boundary the last window's requests stop counting, so a client that fills a window right before \
it ends can fill the next one right after.";

const FIXED: &str = "Fixed in `src/window.ts`: the previous window now counts for the share of it \
that still overlaps, so the limit holds across a boundary.

- `test/window.test.ts` fills a window in its last 10 ms, then checks that only one more request \
gets through after it rolls
- 5 of 5 tests pass

This matches the October incident: a client at the limit got about twice its rate for as long as \
it kept landing on the boundary. Nothing is committed yet.";

pub(super) fn page(cx: &App) -> AnyElement {
    let t = cx.tokens();
    div()
        .flex()
        .flex_col()
        .size_full()
        .bg(t.color.background_body.hsla())
        .child(window_bar(&t))
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .gap(px(t.space.s2))
                .px(px(t.space.s2))
                .pb(px(t.space.s2))
                .child(sidebar(&t))
                .child(conversation(&t))
                .child(changes(&t)),
        )
        .into_any_element()
}

fn tool(id: &'static str, label: &'static str, icon: &'static [u8]) -> IconButton {
    IconButton::new(id, label, Icon::svg(icon).size(IconSize::Sm))
        .variant(ButtonVariant::Ghost)
        .size(ElementSize::Sm)
}

/// A project's mark.
fn project(t: &Tokens, icon: &'static [u8], (background, text): (Color, Color)) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(20.0))
        .rounded(px(t.radius.inner))
        .bg(background.hsla())
        .text_color(text.hsla())
        .child(Icon::svg(icon).size(IconSize::Xsm))
}

fn window_bar(t: &Tokens) -> Div {
    let c = &t.color;
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(t.space.s1))
        .h(px(44.0))
        .px(px(t.space.s2))
        .child(tool("zr-sidebar", "Toggle sidebar", icons::PANEL_LEFT))
        .child(tool("zr-back", "Back", icons::ARROW_LEFT))
        .child(tool("zr-forward", "Forward", icons::ARROW_RIGHT))
        .child(tool("zr-more", "More", icons::MORE))
        .child(
            Card::new()
                .padding(SpacingStep::S1)
                .flex()
                .flex_row()
                .items_center()
                .gap(px(t.space.s2))
                .w(px(224.0))
                .ml(px(t.space.s2))
                .child(project(
                    t,
                    icons::HEXAGON,
                    (c.background_purple, c.text_purple),
                ))
                .child(
                    div().flex_1().min_w_0().child(
                        Text::new("Fix burst at the rate limit boundary")
                            .role(TextRole::Label)
                            .max_lines(1),
                    ),
                ),
        )
        .child(div().flex_1())
        .child(
            AvatarGroup::new("zr-agents")
                .size(AvatarSize::Sm)
                .child(Avatar::new("zr-codex").name("Codex"))
                .child(Avatar::new("zr-cursor").name("Open"))
                .child(Avatar::new("zr-claude").name("Amp")),
        )
        .child(tool("zr-download", "Update", icons::DOWNLOAD))
        .child(tool("zr-expand", "Expand", icons::MAXIMIZE))
        .child(tool("zr-panel", "Toggle panel", icons::PANEL_RIGHT))
}

#[derive(Clone, Copy)]
enum Agent {
    Claude,
    Codex,
    Droid,
}

impl Agent {
    fn icon(self) -> Icon {
        let (icon, color) = match self {
            Self::Claude => (icons::ASTERISK, IconColor::Orange),
            Self::Codex => (icons::APERTURE, IconColor::Secondary),
            Self::Droid => (icons::ORBIT, IconColor::Secondary),
        };
        Icon::svg(icon).size(IconSize::Sm).color(color)
    }
}

#[derive(Clone, Copy)]
enum Progress {
    Now,
    Done,
    Running,
}

fn sidebar(t: &Tokens) -> Div {
    let c = &t.color;
    let action = |id: &'static str, label: &'static str, icon: &'static [u8]| {
        SideNavItem::new(id, label).icon(Icon::svg(icon).size(IconSize::Sm))
    };
    let chat = |title: &'static str, agent: Agent, progress: Progress| {
        SideNavItem::new(title, title)
            .icon(agent.icon())
            .selected(matches!(progress, Progress::Now))
            .end_content(match progress {
                Progress::Now => Text::new("now")
                    .role(TextRole::Supporting)
                    .color(TextColor::Secondary)
                    .into_any_element(),
                Progress::Done => Icon::svg(icons::SUCCESS)
                    .size(IconSize::Sm)
                    .color(IconColor::Success)
                    .into_any_element(),
                Progress::Running => Spinner::new(SharedString::from(format!("{title}-run")))
                    .size(SpinnerSize::Sm)
                    .into_any_element(),
            })
    };
    let group = |name: &'static str,
                 icon: &'static [u8],
                 colors: (Color, Color),
                 chats: Vec<SideNavItem>| {
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s2))
                    .h(px(32.0))
                    .px(px(t.space.s2))
                    .child(project(t, icon, colors))
                    .child(Text::new(name).role(TextRole::Label)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .ml(px(17.0))
                    .pl(px(t.space.s1))
                    .border_l_1()
                    .border_color(c.border.hsla())
                    .children(chats),
            )
    };
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(SIDEBAR))
        .h_full()
        .p(px(t.space.s2))
        .child(action("zr-new", "New chat", icons::ADD).end_content(Kbd::new("ctrl+n")))
        .child(action("zr-search", "Search", icons::SEARCH).end_content(Kbd::new("ctrl+k")))
        .child(action("zr-pulls", "Pull requests", icons::PULL_REQUEST))
        .child(
            div()
                .px(px(t.space.s2))
                .pt(px(t.space.s5))
                .pb(px(t.space.s1))
                .child(
                    Text::new("Projects")
                        .role(TextRole::Supporting)
                        .color(TextColor::Secondary),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap(px(t.space.s1))
                .child(group(
                    "api",
                    icons::HEXAGON,
                    (c.background_purple, c.text_purple),
                    vec![
                        chat(
                            "Fix burst at the rate limit boundary",
                            Agent::Claude,
                            Progress::Now,
                        ),
                        chat("Return a real Retry-After", Agent::Codex, Progress::Done),
                        chat(
                            "Sweep idle keys without a lock",
                            Agent::Droid,
                            Progress::Running,
                        ),
                    ],
                ))
                .child(group(
                    "web",
                    icons::PANEL_TOP,
                    (c.background_blue, c.text_blue),
                    vec![
                        chat(
                            "Speed up the dashboard's first load",
                            Agent::Codex,
                            Progress::Running,
                        ),
                        chat("Add dark mode to settings", Agent::Claude, Progress::Done),
                    ],
                ))
                .child(group(
                    "uptime",
                    icons::ACTIVITY,
                    (c.background_green, c.text_green),
                    vec![
                        chat(
                            "Page only when two regions fail",
                            Agent::Claude,
                            Progress::Done,
                        ),
                        chat(
                            "Why Frankfurt flapped overnight",
                            Agent::Droid,
                            Progress::Done,
                        ),
                    ],
                ))
                .child(group(
                    "docs",
                    icons::DOCUMENT,
                    (c.background_orange, c.text_orange),
                    vec![chat(
                        "Write up the October incident",
                        Agent::Codex,
                        Progress::Done,
                    )],
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(t.space.s2))
                .px(px(t.space.s2))
                .child(
                    Avatar::new("zr-local")
                        .name("Local")
                        .has_tooltip(false)
                        .size(AvatarSize::Sm)
                        .status(AvatarStatusDot::new()),
                )
                .child(
                    div()
                        .flex_1()
                        .child(Text::new("Local").role(TextRole::Label)),
                )
                .child(tool("zr-settings", "Settings", icons::COG)),
        )
}

/// What the agent did, folded into a line.
fn steps(text: &'static str) -> Div {
    div().flex().items_center().child(
        Text::new(text)
            .size(TextSize::Sm)
            .color(TextColor::Secondary),
    )
}

fn conversation(t: &Tokens) -> Card {
    let small = |text: &'static str| {
        Text::new(text)
            .size(TextSize::Sm)
            .color(TextColor::Secondary)
    };
    let icon = |icon: &'static [u8]| {
        Icon::svg(icon)
            .size(IconSize::Sm)
            .color(IconColor::Secondary)
    };
    let row = || div().flex().items_center().gap(px(t.space.s1));
    let between = || {
        Icon::new(IconName::ChevronRight)
            .size(IconSize::Xsm)
            .color(IconColor::Secondary)
    };
    let prose = |id: &'static str, text: &'static str| Markdown::new(id, text);
    Card::new()
        .padding(SpacingStep::S0)
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .gap(px(t.space.s5))
                .p(px(t.space.s5))
                .child(
                    ChatMessage::new("zr-asked", ChatMessageSender::User)
                        .child(ChatMessageBubble::new().child(ASKED)),
                )
                .child(steps("Thought process · ran 1 command · read 2 files"))
                .child(prose("zr-found", FOUND))
                .child(steps("Ran 1 command · edited 2 files"))
                .child(prose("zr-fixed", FIXED)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(t.space.s3))
                .px(px(t.space.s5))
                .pb(px(t.space.s4))
                .child(
                    ChatComposer::new("zr-composer")
                        .placeholder("Ask anything, @ to mention...")
                        .footer_action(tool("zr-attach", "Attach", icons::ADD))
                        .send_action(tool("zr-mic", "Dictate", icons::MIC)),
                )
                .child(
                    row()
                        .gap(px(t.space.s4))
                        .px(px(t.space.s2))
                        .child(
                            row()
                                .child(icon(icons::LOCK_OPEN))
                                .child(small("Full access")),
                        )
                        .child(
                            row()
                                .child(icon(icons::FOLDER_OUTLINE))
                                .child(small("studio"))
                                .child(between())
                                .child(small("api"))
                                .child(between())
                                .child(small("main")),
                        )
                        .child(div().flex_1())
                        .child(
                            row()
                                .child(Agent::Claude.icon())
                                .child(small("Opus 5.5"))
                                .child(Badge::new("High")),
                        ),
                ),
        )
}

/// How a line of the diff changed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {
    Same,
    Removed,
    Added,
}

/// A line of the diff: its number, how it changed and its words with their
/// syntax colors.
fn diff_line(t: &Tokens, number: u32, change: Change, words: Vec<(&'static str, Color)>) -> Div {
    let c = &t.color;
    let (background, marker, sign) = match change {
        Change::Same => (None, c.syntax_comment, ""),
        Change::Removed => (Some(c.syntax_removed), c.syntax_removed_marker, "-"),
        Change::Added => (Some(c.syntax_added), c.syntax_added_marker, "+"),
    };
    div()
        .flex()
        .items_center()
        .h(px(22.0))
        .overflow_hidden()
        .when_some(background, |this, color| this.bg(color.hsla()))
        .child(
            div()
                .flex()
                .flex_none()
                .justify_end()
                .w(px(52.0))
                .text_color(c.syntax_comment.hsla())
                .child(mono(number.to_string())),
        )
        .child(
            div()
                .flex_none()
                .w(px(28.0))
                .pl(px(6.0))
                .text_color(marker.hsla())
                .child(mono(sign)),
        )
        .children(words.into_iter().map(|(text, color)| {
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_color(color.hsla())
                .child(mono(text))
        }))
}

fn mono(text: impl Into<SharedString>) -> Text {
    Text::new(text)
        .role(TextRole::Code)
        .size(TextSize::Xsm)
        .color(TextColor::Inherit)
}

fn diff(t: &Tokens) -> Div {
    let c = &t.color;
    let (plain, key, func, kind, num, sign, note) = (
        c.syntax_variable,
        c.syntax_keyword,
        c.syntax_function,
        c.syntax_type,
        c.syntax_number,
        c.syntax_punctuation,
        c.syntax_comment,
    );
    let line = |number, change, words| diff_line(t, number, change, words);
    div()
        .flex()
        .flex_col()
        .bg(c.syntax_background.hsla())
        .child(
            div()
                .flex()
                .items_center()
                .h(px(24.0))
                .px(px(t.space.s3))
                .bg(c.background_muted.hsla())
                .text_color(c.text_secondary.hsla())
                .child(mono("@@ -20,7 +20,9 @@  export class SlidingWindow {")),
        )
        .child(line(
            20,
            Change::Same,
            vec![
                ("estimate", func),
                ("(", sign),
                ("now", plain),
                (" = ", sign),
                ("Date", kind),
                (".", sign),
                ("now", func),
                ("()): ", sign),
                ("number", kind),
                (" {", sign),
            ],
        ))
        .child(line(
            21,
            Change::Same,
            vec![
                ("  this", key),
                (".", sign),
                ("roll", func),
                ("(", sign),
                ("now", plain),
                (");", sign),
            ],
        ))
        .child(line(
            22,
            Change::Same,
            vec![
                ("  const ", key),
                ("into", plain),
                (" = (", sign),
                ("now", plain),
                (" - ", sign),
                ("this", key),
                (".start) / ", plain),
                ("this", key),
                (".windowMs;", plain),
            ],
        ))
        .child(line(
            23,
            Change::Removed,
            vec![
                ("  return ", key),
                ("this", key),
                (".current + ", plain),
                ("this", key),
                (".previous * ", plain),
                ("Math", kind),
                (".", sign),
                ("floor", func),
                ("(", sign),
                ("1", num),
                (" - into);", plain),
            ],
        ))
        .child(line(
            23,
            Change::Added,
            vec![(
                "  // The previous window counts for the part of it that still",
                note,
            )],
        ))
        .child(line(
            24,
            Change::Added,
            vec![(
                "  // last `windowMs`. Rounding that share down dropped it",
                note,
            )],
        ))
        .child(line(
            25,
            Change::Added,
            vec![
                ("  return ", key),
                ("this", key),
                (".current + ", plain),
                ("this", key),
                (".previous * (", plain),
                ("1", num),
                (" - into);", plain),
            ],
        ))
        .child(line(26, Change::Same, vec![("}", sign)]))
        .child(line(27, Change::Same, vec![]))
        .child(line(
            28,
            Change::Same,
            vec![(
                "/** Counts one request, or refuses it when the window is full. */",
                note,
            )],
        ))
}

fn changes(t: &Tokens) -> Card {
    let c = &t.color;
    let count = |added: &'static str, removed: &'static str| {
        div()
            .flex()
            .gap(px(t.space.s2))
            .child(
                div().text_color(c.text_success.hsla()).child(
                    Text::new(added)
                        .size(TextSize::Sm)
                        .color(TextColor::Inherit),
                ),
            )
            .child(
                div().text_color(c.text_error.hsla()).child(
                    Text::new(removed)
                        .size(TextSize::Sm)
                        .color(TextColor::Inherit),
                ),
            )
    };
    let row = || {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(t.space.s2))
            .h(px(36.0))
            .px(px(t.space.s3))
    };
    let folder = |name: &'static str| {
        row()
            .child(
                Icon::new(IconName::ChevronDown)
                    .size(IconSize::Xsm)
                    .color(IconColor::Secondary),
            )
            .child(
                div().flex_1().child(
                    Text::new(name)
                        .size(TextSize::Sm)
                        .color(TextColor::Secondary),
                ),
            )
            .child(
                Text::new("1")
                    .role(TextRole::Supporting)
                    .color(TextColor::Secondary),
            )
    };
    let file = |name: &'static str, added: &'static str, removed: &'static str, open: bool| {
        row()
            .child(Checkbox::new(name, name).label_hidden(true).checked(open))
            .child(Badge::new("M").variant(BadgeVariant::Warning))
            .child(div().flex_1().child(Text::new(name).role(TextRole::Label)))
            .child(count(added, removed))
            .child(
                Icon::new(if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .size(IconSize::Xsm)
                .color(IconColor::Secondary),
            )
    };
    Card::new()
        .padding(SpacingStep::S0)
        .flex()
        .flex_col()
        .flex_none()
        .w(px(CHANGES))
        .h_full()
        .overflow_hidden()
        .child(
            div().px(px(t.space.s3)).pt(px(t.space.s2)).child(
                TabList::new("zr-tabs")
                    .value("changes")
                    .tab(Tab::new("changes", "Changes"))
                    .tab(Tab::new("terminal", "Terminal"))
                    .tab(Tab::new("files", "Files")),
            ),
        )
        .child(
            row()
                .h(px(44.0))
                .child(
                    Icon::svg(icons::EDIT)
                        .size(IconSize::Sm)
                        .color(IconColor::Secondary),
                )
                .child(
                    div().flex_1().child(
                        Text::new("Working tree")
                            .size(TextSize::Sm)
                            .color(TextColor::Secondary),
                    ),
                )
                .child(
                    Token::new("zr-branch", "main")
                        .icon(Icon::svg(icons::BRANCH).size(IconSize::Xsm)),
                )
                .child(tool("zr-changes-more", "More", icons::MORE)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .mx(px(t.space.s3))
                .rounded(px(t.radius.element))
                .border_1()
                .border_color(c.border.hsla())
                .overflow_hidden()
                .child(
                    row()
                        .h(px(40.0))
                        .child(
                            Checkbox::new("zr-all", "All files")
                                .label_hidden(true)
                                .indeterminate(true),
                        )
                        .child(
                            div()
                                .flex_1()
                                .child(Text::new("2 files in 2 folders").size(TextSize::Sm)),
                        )
                        .child(count("+12", "−1"))
                        .child(tool("zr-split", "Split view", icons::SPLIT))
                        .child(tool("zr-wrap", "Wrap lines", icons::WRAP)),
                )
                .child(Divider::horizontal())
                .child(folder("src"))
                .child(file("window.ts", "+3", "−1", true))
                .child(diff(t))
                .child(folder("test"))
                .child(file("window.test.ts", "+9", "−0", false)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(t.space.s3))
                .p(px(t.space.s3))
                .child(
                    TextInput::new("zr-message", "Commit message")
                        .label_hidden(true)
                        .placeholder("What changed, and why"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(t.space.s2))
                        .child(
                            Avatar::new("zr-mara")
                                .name("Mara Okafor")
                                .has_tooltip(false)
                                .size(AvatarSize::Sm),
                        )
                        .child(
                            div()
                                .flex_1()
                                .child(Text::new("Mara Okafor").role(TextRole::Label)),
                        )
                        .child(
                            Button::new("zr-commit", "Commit")
                                .variant(ButtonVariant::Primary)
                                .size(ElementSize::Sm),
                        ),
                ),
        )
}
