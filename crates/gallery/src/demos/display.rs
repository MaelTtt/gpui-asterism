//! Components that show something: badges, avatars, icons, progress, times.

use gpui_asterism::{prelude::FluentBuilder as _, *};

use crate::{Gallery, PICTURES, picture, row};

impl Gallery {
    pub(super) fn badges(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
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
            .into_any_element()
    }

    pub(super) fn tokens(&self, cx: &mut Context<'_, Self>) -> AnyElement {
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
            .into_any_element()
    }

    pub(super) fn empty_states(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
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
                            Button::new("empty-import", "Import").variant(ButtonVariant::Secondary),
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
            .into_any_element()
    }

    pub(super) fn avatars(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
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
                            .children(team[..4].iter().map(|name| Avatar::new(*name).name(*name)))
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
            .into_any_element()
    }

    pub(super) fn metadata_lists(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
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
            .into_any_element()
    }

    pub(super) fn progress(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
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
                    .format_value_label(|value, max| format!("{value:.1} of {max:.0} GB").into())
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
            .into_any_element()
    }

    pub(super) fn timers(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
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
            .into_any_element()
    }

    pub(super) fn timestamps(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        let hours = |n: u64| std::time::Duration::from_secs(n * 3600);
        // 2025-03-21T20:11:53Z.
        let released = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_742_587_913);
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                row()
                    .items_baseline()
                    .child(Timestamp::new("ts-relative", self.build_started - hours(2)).live(true))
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
                    .child(Timestamp::new("ts-date", released).format(TimestampFormat::DateLong))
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
            .into_any_element()
    }

    pub(super) fn spinners(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let t = cx.tokens();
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
            .into_any_element()
    }

    pub(super) fn icons(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let t = cx.tokens();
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
            .into_any_element()
    }

    pub(super) fn nav_icons(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let t = cx.tokens();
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
            .into_any_element()
    }

    pub(super) fn status_dots(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let t = cx.tokens();
        row()
            .gap_5()
            .children(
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
            .into_any_element()
    }

    pub(super) fn skeletons(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let t = cx.tokens();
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
            .into_any_element()
    }

    pub(super) fn thumbnails(&self, cx: &mut Context<'_, Self>) -> AnyElement {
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
            .into_any_element()
    }
}
