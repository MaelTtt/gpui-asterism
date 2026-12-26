//! A static mock-up: how Discord's window would look made of our components.

use gpui_asterism::{
    prelude::FluentBuilder as _,
    tokens::{Color, Tokens},
    *,
};

use super::icons;
use crate::picture;

const RAIL: f32 = 72.0;
const CHANNELS: f32 = 248.0;
const MEMBERS: f32 = 248.0;

#[derive(Clone, Copy)]
enum Face {
    Cat,
    Robot,
    Smile,
    Peaks,
    Planet,
}

#[derive(Clone, Copy)]
struct Person {
    name: &'static str,
    face: Face,
    colors: (&'static str, &'static str),
    status: AvatarStatusDotVariant,
    activity: Option<&'static str>,
}

const fn person(
    name: &'static str,
    face: Face,
    colors: (&'static str, &'static str),
    status: AvatarStatusDotVariant,
    activity: Option<&'static str>,
) -> Person {
    Person {
        name,
        face,
        colors,
        status,
        activity,
    }
}

use AvatarStatusDotVariant::{Error as Busy, Neutral as Away, Success as Online};

const MAEL: Person = person(
    "Mael",
    Face::Planet,
    ("#6d5dfc", "#22c3ee"),
    Online,
    Some("Building a UI library"),
);
const NOVA: Person = person(
    "nova",
    Face::Cat,
    ("#ff7a59", "#ffc24b"),
    Online,
    Some("Reviewing pull requests"),
);
const JUNO: Person = person(
    "juno.rs",
    Face::Robot,
    ("#0fa968", "#8be36b"),
    Busy,
    Some("Do not disturb, compiling"),
);
const THEO: Person = person("Theo", Face::Peaks, ("#2563eb", "#93c5fd"), Online, None);
const IRIS: Person = person(
    "iris",
    Face::Smile,
    ("#db2777", "#fda4cf"),
    Away,
    Some("Listening to Spotify"),
);
const OTTO: Person = person("otto", Face::Cat, ("#475569", "#a5b4c8"), Online, None);
const SAGE: Person = person("sage", Face::Peaks, ("#b45309", "#fcd34d"), Away, None);
const FERRIS: Person = person(
    "FerrisBot",
    Face::Robot,
    ("#dc2626", "#fb923c"),
    Online,
    Some("Watching #ci"),
);

impl Face {
    fn drawing(self) -> &'static str {
        match self {
            Self::Cat => {
                "<path d='M18 26 22 12l12 9h12l12-9 4 14a24 24 0 1 1-44 0z' fill='#fff' \
                 fill-opacity='.92'/><circle cx='32' cy='38' r='3.5' fill='#1f2937'/><circle \
                 cx='48' cy='38' r='3.5' fill='#1f2937'/><path d='M36 46q4 4 8 0' \
                 stroke='#1f2937' stroke-width='2.5' fill='none' stroke-linecap='round'/>"
            }
            Self::Robot => {
                "<path d='M40 12v10' stroke='#fff' stroke-width='4' stroke-linecap='round'/><circle \
                 cx='40' cy='11' r='4' fill='#fff'/><rect x='18' y='22' width='44' height='36' \
                 rx='11' fill='#fff' fill-opacity='.94'/><circle cx='31' cy='38' r='4.5' \
                 fill='#1f2937'/><circle cx='49' cy='38' r='4.5' fill='#1f2937'/><path \
                 d='M32 49h16' stroke='#1f2937' stroke-width='3' stroke-linecap='round'/>"
            }
            Self::Smile => {
                "<circle cx='40' cy='40' r='24' fill='#fff' fill-opacity='.94'/><path d='M29 \
                 35q3-4 6 0M45 35q3-4 6 0M29 45q11 12 22 0' stroke='#1f2937' stroke-width='3' \
                 fill='none' stroke-linecap='round'/>"
            }
            Self::Peaks => {
                "<circle cx='56' cy='24' r='8' fill='#fff' fill-opacity='.9'/><path d='M0 68 26 \
                 32l16 22 10-12 28 30v8H0z' fill='#fff' fill-opacity='.55'/><path d='M0 80V72l22-20 \
                 22 18 14-10 22 16v4z' fill='#fff' fill-opacity='.9'/>"
            }
            Self::Planet => {
                "<circle cx='40' cy='40' r='17' fill='#fff' fill-opacity='.95'/><ellipse cx='40' \
                 cy='40' rx='30' ry='8' transform='rotate(-24 40 40)' fill='none' stroke='#fff' \
                 stroke-opacity='.8' stroke-width='3.5'/><circle cx='18' cy='18' r='2.5' \
                 fill='#fff'/><circle cx='62' cy='60' r='2' fill='#fff'/>"
            }
        }
    }
}

impl Person {
    fn avatar(self, place: &str) -> Avatar {
        let (from, to) = self.colors;
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 80 80' width='160' \
             height='160'><defs><linearGradient id='g' x1='0' y1='0' x2='1' y2='1'><stop \
             stop-color='{from}'/><stop offset='1' stop-color='{to}'/></linearGradient></defs><rect \
             width='80' height='80' fill='url(#g)'/>{}</svg>",
            self.face.drawing()
        );
        Avatar::new(SharedString::from(format!("{place}-{}", self.name)))
            .name(self.name)
            .has_tooltip(false)
            .src(picture(&svg))
    }

    fn with_status(self, place: &str) -> Avatar {
        self.avatar(place)
            .status(AvatarStatusDot::new().variant(self.status))
    }
}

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
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .w(px(RAIL + CHANNELS))
                        .h_full()
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .min_h_0()
                                .child(servers(&t))
                                .child(channels(&t)),
                        )
                        .child(own_panel(&t)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .bg(t.color.background_surface.hsla())
                        .border_t_1()
                        .border_color(t.color.border.hsla())
                        .child(channel_bar())
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .min_h_0()
                                .child(conversation(&t))
                                .child(members(&t)),
                        ),
                ),
        )
        .into_any_element()
}

fn tool(id: &'static str, label: &'static str, icon: &'static [u8]) -> IconButton {
    IconButton::new(id, label, Icon::svg(icon).size(IconSize::Md))
        .variant(ButtonVariant::Ghost)
        .size(ElementSize::Sm)
}

fn window_bar(t: &Tokens) -> Div {
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(36.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(t.space.s2))
                .child(server_tile(t, "A", t.color.accent, t.color.on_accent, 20.0))
                .child(Text::new("Asterism").role(TextRole::Label)),
        )
        .child(
            div()
                .absolute()
                .right(px(t.space.s2))
                .flex()
                .gap(px(t.space.s1))
                .child(tool("dc-inbox", "Inbox", icons::INBOX))
                .child(tool("dc-help", "Help", icons::HELP)),
        )
}

fn server_tile(
    t: &Tokens,
    label: impl Into<SharedString>,
    background: Color,
    text: Color,
    side: f32,
) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side))
        .rounded(px(if side < 30.0 {
            t.radius.inner
        } else {
            t.radius.container
        }))
        .bg(background.hsla())
        .text_color(text.hsla())
        .child(
            Text::new(label)
                .size(if side < 30.0 {
                    TextSize::Xsm
                } else {
                    TextSize::Base
                })
                .weight(TextWeight::Semibold)
                .color(TextColor::Inherit),
        )
}

fn servers(t: &Tokens) -> Div {
    let c = &t.color;
    let server = |label: &'static str, background: Color, text: Color, state: (bool, u32)| {
        let (selected, mentions) = state;
        div()
            .relative()
            .flex()
            .flex_none()
            .justify_center()
            .w_full()
            .child(server_tile(t, label, background, text, 44.0))
            .when(selected, |this| {
                this.child(
                    div()
                        .absolute()
                        .left_0()
                        .top(px(4.0))
                        .h(px(36.0))
                        .w(px(4.0))
                        .rounded_r(px(4.0))
                        .bg(c.text_primary.hsla()),
                )
            })
            .when(mentions > 0, |this| {
                this.child(
                    div()
                        .absolute()
                        .right(px(6.0))
                        .bottom(px(-4.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(20.0))
                        .rounded_full()
                        .border_2()
                        .border_color(c.background_body.hsla())
                        .bg(c.error.hsla())
                        .text_color(c.on_error.hsla())
                        .child(
                            Text::new(mentions.to_string())
                                .size(TextSize::S2xs)
                                .weight(TextWeight::Bold)
                                .color(TextColor::Inherit),
                        ),
                )
            })
    };
    div()
        .flex()
        .flex_col()
        .flex_none()
        .items_center()
        .gap(px(t.space.s2))
        .w(px(RAIL))
        .h_full()
        .pt(px(t.space.s1))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(44.0))
                .rounded(px(t.radius.container))
                .bg(c.background_muted.hsla())
                .child(Icon::svg(icons::CHATS).color(IconColor::Primary)),
        )
        .child(div().w(px(32.0)).child(Divider::horizontal()))
        .child(server("A", c.accent, c.on_accent, (true, 0)))
        .child(server("Rs", c.background_orange, c.text_orange, (false, 3)))
        .child(server("Ze", c.background_purple, c.text_purple, (false, 0)))
        .child(server("GP", c.background_teal, c.text_teal, (false, 0)))
        .child(server("La", c.background_pink, c.text_pink, (false, 1)))
        .child(server("Fd", c.background_green, c.text_green, (false, 0)))
        .child(server("Yt", c.background_yellow, c.text_yellow, (false, 0)))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(44.0))
                .rounded(px(t.radius.container))
                .bg(c.background_muted.hsla())
                .child(Icon::svg(icons::ADD).color(IconColor::Success)),
        )
}

fn channel(id: &'static str, label: &'static str, icon: &'static [u8]) -> SideNavItem {
    SideNavItem::new(id, label).icon(
        Icon::svg(icon)
            .size(IconSize::Sm)
            .color(IconColor::Secondary),
    )
}

fn channels(t: &Tokens) -> Div {
    let c = &t.color;
    let speaker = |who: Person, live: bool| {
        div()
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .h(px(30.0))
            .pl(px(t.space.s8))
            .pr(px(t.space.s2))
            .child(who.avatar("voice").size(AvatarSize::Xsm))
            .child(
                div().flex_1().min_w_0().child(
                    Text::new(who.name)
                        .size(TextSize::Sm)
                        .color(TextColor::Secondary),
                ),
            )
            .when(live, |this| {
                this.child(Badge::new("Live").variant(BadgeVariant::Error))
            })
    };
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(CHANNELS))
        .h_full()
        .overflow_hidden()
        .rounded_tl(px(t.radius.container))
        .border_1()
        .border_color(c.border.hsla())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(t.space.s1))
                .h(px(48.0))
                .pl(px(t.space.s4))
                .pr(px(t.space.s2))
                .border_b_1()
                .border_color(c.border.hsla())
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .items_center()
                        .gap(px(t.space.s1))
                        .child(Text::new("Asterism").weight(TextWeight::Semibold))
                        .child(Icon::new(IconName::ChevronDown).size(IconSize::Xsm)),
                )
                .child(tool("dc-invite", "Invite people", icons::INVITE)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(t.space.s2))
                .p(px(t.space.s2))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            channel("dc-events", "Events", icons::CALENDAR)
                                .end_content(Badge::new("2").variant(BadgeVariant::Neutral)),
                        )
                        .child(channel("dc-members-nav", "Members", icons::USERS)),
                )
                .child(Divider::horizontal())
                .child(
                    SideNavSection::new("Information")
                        .child(channel("dc-rules", "rules", icons::BOOKMARK))
                        .child(channel("dc-news", "announcements", icons::MEGAPHONE)),
                )
                .child(
                    SideNavSection::new("Text channels")
                        .child(channel("dc-general", "general", icons::HASH).selected(true))
                        .child(
                            channel("dc-showcase", "showcase", icons::HASH)
                                .end_content(Badge::new("3").variant(BadgeVariant::Error)),
                        )
                        .child(channel("dc-components", "components", icons::HASH))
                        .child(channel("dc-ci", "ci", icons::HASH)),
                )
                .child(
                    SideNavSection::new("Voice channels")
                        .child(channel("dc-lounge", "Lounge", icons::SPEAKER))
                        .child(speaker(NOVA, true))
                        .child(speaker(THEO, false))
                        .child(channel("dc-pairing", "Pairing", icons::SPEAKER)),
                ),
        )
}

/// The panel about the user, which floats under the servers and channels.
fn own_panel(t: &Tokens) -> Div {
    div()
        .flex_none()
        .px(px(t.space.s2))
        .pb(px(t.space.s2))
        .child(
            Card::new()
                .padding(SpacingStep::S2)
                .elevation(Elevation::Low)
                .flex()
                .flex_row()
                .items_center()
                .gap(px(t.space.s2))
                .child(MAEL.with_status("own"))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(Text::new("Mael").role(TextRole::Label))
                        .child(
                            Text::new("Online")
                                .role(TextRole::Supporting)
                                .color(TextColor::Secondary),
                        ),
                )
                .child(tool("dc-mute", "Mute", icons::MIC))
                .child(tool("dc-deafen", "Deafen", icons::HEADPHONES))
                .child(tool("dc-settings", "User settings", icons::COG)),
        )
}

fn channel_bar() -> Toolbar {
    Toolbar::new("dc-channel-bar", "Channel")
        .dividers([SectionDivider::Bottom])
        .h(px(48.0))
        .start(
            HStack::new()
                .gap(SpacingStep::S2)
                .v_align(StackAlign::Center)
                .child(Icon::svg(icons::HASH).color(IconColor::Secondary))
                .child(Text::new("general").weight(TextWeight::Semibold))
                .child(div().h(px(20.0)).child(Divider::vertical()))
                .child(
                    Text::new("Talk about anything, as long as it compiles")
                        .size(TextSize::Sm)
                        .color(TextColor::Secondary),
                ),
        )
        .end(tool("dc-threads", "Threads", icons::CHATS))
        .end(tool("dc-notifications", "Notifications", icons::BELL))
        .end(tool("dc-pins", "Pinned messages", icons::PIN))
        .end(tool("dc-show-members", "Member list", icons::USERS))
        .end(
            div().w(px(200.0)).child(
                TextInput::new("dc-search", "Search Asterism")
                    .label_hidden(true)
                    .size(ElementSize::Sm)
                    .placeholder("Search Asterism")
                    .start_icon(Icon::svg(icons::SEARCH).size(IconSize::Sm)),
            ),
        )
}

fn message(
    t: &Tokens,
    who: Person,
    color: Color,
    time: &'static str,
    text: &'static str,
    rest: Vec<AnyElement>,
) -> Div {
    div()
        .flex()
        .gap(px(t.space.s4))
        .px(px(t.space.s4))
        .child(who.avatar(time).size_px(40.0))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(t.space.s1))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(t.space.s2))
                        .child(
                            div().text_color(color.hsla()).child(
                                Text::new(who.name)
                                    .weight(TextWeight::Semibold)
                                    .color(TextColor::Inherit),
                            ),
                        )
                        .when(
                            matches!(who.face, Face::Robot) && who.name == "FerrisBot",
                            |this| this.child(Badge::new("App").variant(BadgeVariant::Blue)),
                        )
                        .child(
                            Text::new(time)
                                .role(TextRole::Supporting)
                                .color(TextColor::Secondary),
                        ),
                )
                .child(
                    Markdown::new(SharedString::from(format!("dc-text-{time}")), text)
                        .density(MarkdownDensity::Compact),
                )
                .children(rest),
        )
}

fn reactions(id: &'static str, list: &[(&'static str, bool)], t: &Tokens) -> AnyElement {
    div()
        .flex()
        .gap(px(t.space.s1))
        .pt(px(t.space.s1))
        .children(list.iter().map(|(label, mine)| {
            Token::new(SharedString::from(format!("{id}-{label}")), *label).color(if *mine {
                TokenColor::Blue
            } else {
                TokenColor::Gray
            })
        }))
        .into_any_element()
}

fn build_card(t: &Tokens) -> AnyElement {
    let fact = |name: &'static str, value: &'static str| {
        div()
            .flex()
            .flex_col()
            .child(
                Text::new(name)
                    .role(TextRole::Supporting)
                    .color(TextColor::Secondary),
            )
            .child(Text::new(value).role(TextRole::Label))
    };
    Card::new()
        .variant(CardVariant::Muted)
        .padding(SpacingStep::S3)
        .w(px(440.0))
        .flex()
        .flex_col()
        .gap(px(t.space.s3))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(Text::new("Build #412 on main").weight(TextWeight::Semibold))
                .child(Badge::new("Passed").variant(BadgeVariant::Success)),
        )
        .child(
            div()
                .flex()
                .gap(px(t.space.s8))
                .child(fact("Linux", "2 min 41"))
                .child(fact("macOS", "3 min 12"))
                .child(fact("Windows", "4 min 05")),
        )
        .into_any_element()
}

fn conversation(t: &Tokens) -> Div {
    let c = &t.color;
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .justify_end()
                .overflow_hidden()
                .gap(px(t.space.s5))
                .pb(px(t.space.s5))
                .child(message(
                    t,
                    NOVA,
                    c.text_orange,
                    "9:58 AM",
                    "Morning! Has anyone tried the new sliding lists yet?",
                    vec![],
                ))
                .child(
                    div()
                        .px(px(t.space.s4))
                        .child(Divider::horizontal().label("December 26, 2026")),
                )
                .child(message(
                    t,
                    JUNO,
                    c.text_green,
                    "10:12 AM",
                    "Yes, ten thousand rows and it doesn't blink. This is all it takes:\n\n\
                     ```rust\nList::new(\"rows\").virtual_items(10_000, |index, _, _| {\n    \
                     ListItem::new(index, format!(\"Row {index}\"))\n})\n```",
                    vec![reactions(
                        "dc-r1",
                        &[("🔥 8", true), ("🦀 5", false), ("👀 2", false)],
                        t,
                    )],
                ))
                .child(message(
                    t,
                    FERRIS,
                    c.text_red,
                    "10:15 AM",
                    "All checks passed on `main`.",
                    vec![build_card(t)],
                ))
                .child(message(
                    t,
                    IRIS,
                    c.text_pink,
                    "10:21 AM",
                    "Wait, this whole window is **made of our own components**? I thought it was \
                     the real thing for a second.",
                    vec![reactions("dc-r2", &[("😂 4", false), ("💜 6", true)], t)],
                ))
                .child(message(
                    t,
                    MAEL,
                    c.text_purple,
                    "10:22 AM",
                    "Every button, badge and avatar. Change the theme and all of it follows.",
                    vec![],
                )),
        )
        .child(
            div().px(px(t.space.s2)).pb(px(t.space.s2)).child(
                Card::new()
                    .padding(SpacingStep::S2)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(t.space.s2))
                    .h(px(56.0))
                    .child(tool("dc-attach", "Attach", icons::PLUS_CIRCLE))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Text::new("Message #general").color(TextColor::Placeholder)),
                    )
                    .child(tool("dc-gift", "Send a gift", icons::GIFT))
                    .child(tool("dc-gif", "GIF", icons::GIF))
                    .child(tool("dc-sticker", "Stickers", icons::STICKER))
                    .child(tool("dc-emoji", "Emoji", icons::SMILE)),
            ),
        )
}

fn members(t: &Tokens) -> Div {
    let group = |title: &'static str, people: &[(Person, Color)]| {
        div()
            .flex()
            .flex_col()
            .child(
                div().px(px(t.space.s2)).pb(px(t.space.s1)).child(
                    Text::new(format!("{title} — {}", people.len()))
                        .role(TextRole::Supporting)
                        .color(TextColor::Secondary),
                ),
            )
            .children(people.iter().map(|(who, color)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s3))
                    .h(px(46.0))
                    .px(px(t.space.s2))
                    .child(who.with_status("member").size_px(32.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div().text_color(color.hsla()).child(
                                    Text::new(who.name)
                                        .role(TextRole::Label)
                                        .color(TextColor::Inherit),
                                ),
                            )
                            .when_some(who.activity, |this, activity| {
                                this.child(
                                    Text::new(activity)
                                        .role(TextRole::Supporting)
                                        .color(TextColor::Secondary)
                                        .max_lines(1),
                                )
                            }),
                    )
            }))
    };
    let c = &t.color;
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(t.space.s5))
        .w(px(MEMBERS))
        .h_full()
        .px(px(t.space.s2))
        .py(px(t.space.s5))
        .border_l_1()
        .border_color(c.border.hsla())
        .child(group(
            "Maintainers",
            &[(MAEL, c.text_purple), (NOVA, c.text_orange)],
        ))
        .child(group(
            "Contributors",
            &[
                (JUNO, c.text_green),
                (IRIS, c.text_pink),
                (THEO, c.text_blue),
            ],
        ))
        .child(group("Bots", &[(FERRIS, c.text_red)]))
        .child(group(
            "Members",
            &[(OTTO, c.text_primary), (SAGE, c.text_primary)],
        ))
}
