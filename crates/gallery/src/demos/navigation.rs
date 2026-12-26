//! Navigation bars, tabs, steps and pages.

use gpui_asterism::*;

use crate::{Gallery, SHELL_PAGES, row};

impl Gallery {
    pub(super) fn tabs(&self, cx: &mut Context<'_, Self>) -> AnyElement {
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
                .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                    this.topic = value.clone();
                    cx.notify();
                })),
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
            .into_any_element()
    }

    pub(super) fn pagination(&self, cx: &mut Context<'_, Self>) -> AnyElement {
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
            .into_any_element()
    }

    pub(super) fn breadcrumbs(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                Breadcrumbs::new("breadcrumbs-default")
                    .child(BreadcrumbItem::new("crumb-home", "Home").href("https://example.com"))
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
            .into_any_element()
    }

    pub(super) fn steppers(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let steps = || {
            [
                Step::new("Account").description("Email and password"),
                Step::new("Profile").description("Your name"),
                Step::new("Payment").status(StepStatus::Warning),
                Step::new("Review").optional(true),
            ]
        };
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
            .into_any_element()
    }

    pub(super) fn side_navs(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let t = cx.tokens();
        let nav_selected = self.nav_selected.clone();
        let nav_collapsed = self.nav_collapsed;
        let pick_nav = |key: &'static str| {
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.nav_selected = key.into();
                cx.notify();
            })
        };
        div()
            .flex()
            .gap(px(t.space.s3))
            .child(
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
            .into_any_element()
    }

    pub(super) fn top_navs(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let t = cx.tokens();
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
            [("North harbor", "Ferries"), ("South harbor", "Containers")].map(|(name, traffic)| {
                NavHeadingMenuItem::new(name)
                    .description(traffic)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.top_harbor = name.into();
                        cx.notify();
                    }))
            }),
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
            .into_any_element()
    }

    pub(super) fn app_shells(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let t = cx.tokens();
        let shell = |id: &'static str, breakpoint: AppShellBreakpoint| {
            let (gallery, page) = (cx.entity(), self.shell_page.clone());
            let shell =
                AppShell::new(id)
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
            .into_any_element()
    }
}
