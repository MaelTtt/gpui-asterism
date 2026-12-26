//! Page templates built from gpui-asterism components, like the templates on
//! Astryx's website. All but Dashboard and Login are Astryx's own.

mod ai_chat;
mod contact_form;
mod file_explorer;
mod icons;
mod kanban_board;
mod login_pages;
mod settings_panels;

pub(crate) use ai_chat::AiChat;
pub(crate) use contact_form::ContactForm;
pub(crate) use file_explorer::FileExplorer;
pub(crate) use kanban_board::KanbanBoard;
pub(crate) use login_pages::LoginPage;
pub(crate) use settings_panels::SettingsPanels;

use gpui_asterism::{prelude::FluentBuilder as _, tokens::Tokens, *};

use crate::Gallery;

/// A page template the gallery shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Template {
    /// A conversation with an agent beside the document it wrote.
    AiChat,
    /// A lead's details and project, checked when the form is sent.
    ContactForm,
    /// A store's analytics dashboard: navigation, stats, a chart, orders.
    Dashboard,
    /// Folders opened side by side in columns, and a file's details.
    FileExplorer,
    /// A sprint's tasks as cards, dragged between columns.
    KanbanBoard,
    /// A sign-in page: a form beside a testimonial panel.
    Login,
    /// A sign-in form in a centered card.
    LoginCard,
    /// A sign-in form beside a cover, or under it in a narrow window.
    LoginSplit,
    /// An account's settings: sections beside their list, edited in place.
    SettingsPanels,
}

impl Template {
    pub const ALL: [Self; 9] = [
        Self::AiChat,
        Self::ContactForm,
        Self::Dashboard,
        Self::FileExplorer,
        Self::KanbanBoard,
        Self::Login,
        Self::LoginCard,
        Self::LoginSplit,
        Self::SettingsPanels,
    ];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::AiChat => "AI Chat",
            Self::ContactForm => "Contact Form",
            Self::Dashboard => "Dashboard",
            Self::FileExplorer => "File Explorer",
            Self::KanbanBoard => "Kanban Board",
            Self::Login => "Login",
            Self::LoginCard => "Login Card",
            Self::LoginSplit => "Login Split",
            Self::SettingsPanels => "Settings Panels",
        }
    }

    /// The name used on the command line (`--page templates/<slug>`).
    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Self::AiChat => "ai-chat",
            Self::ContactForm => "contact-form",
            Self::Dashboard => "dashboard",
            Self::FileExplorer => "file-explorer",
            Self::KanbanBoard => "kanban-board",
            Self::Login => "login",
            Self::LoginCard => "login-card",
            Self::LoginSplit => "login-split",
            Self::SettingsPanels => "settings-panels",
        }
    }

    /// The templates index's filter it falls under.
    #[must_use]
    pub fn category(self) -> &'static str {
        self.name()
    }

    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::AiChat => "A conversation with an agent beside the document it wrote.",
            Self::ContactForm => "A form of every kind of field, checked when it is sent.",
            Self::Dashboard => "Store analytics with navigation, stats, a chart and recent orders.",
            Self::FileExplorer => "Folders opened side by side in columns, and a file's details.",
            Self::KanbanBoard => "A sprint's tasks as cards, dragged between columns.",
            Self::Login => "A sign-in form beside a testimonial panel.",
            Self::LoginCard => "A sign-in form in a centered card.",
            Self::LoginSplit => "A sign-in form beside a cover.",
            Self::SettingsPanels => "Account settings beside their list, edited in place.",
        }
    }

    /// Where the index card places the full-size template so its most
    /// telling part shows.
    pub(crate) fn thumbnail_offset(self) -> (f32, f32) {
        match self {
            Self::ContactForm => (-150.0, -120.0),
            Self::Dashboard => (-200.0, -8.0),
            Self::Login => (-87.0, -86.0),
            Self::LoginCard => (-364.0, -80.0),
            Self::LoginSplit => (-50.0, -90.0),
            _ => (0.0, 0.0),
        }
    }
}

/// What a template says in a toast where an app would act.
fn demo(message: impl Into<SharedString>, cx: &mut App) {
    let message = message.into();
    show_toast(ToastOptions::new(message.clone()).unique_id(message), cx);
}

/// `value` with thousands separators.
fn thousands(value: f64) -> String {
    let digits = format!("{:.0}", value.round());
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn brand(t: &Tokens) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded(px(t.radius.element))
        .bg(t.color.accent.hsla())
        .text_color(t.color.on_accent.hsla())
        .child(
            Text::new("A")
                .weight(TextWeight::Bold)
                .color(TextColor::Inherit),
        )
}

impl Gallery {
    pub(crate) fn template(
        &mut self,
        template: Template,
        narrow: bool,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        match template {
            Template::AiChat => self
                .ai_chat
                .get_or_insert_with(|| cx.new(|_| AiChat::new()))
                .clone()
                .into_any_element(),
            Template::ContactForm => self
                .contact_form
                .get_or_insert_with(|| cx.new(|_| ContactForm::default()))
                .clone()
                .into_any_element(),
            Template::Dashboard => self.dashboard(narrow, cx),
            Template::FileExplorer => self
                .file_explorer
                .get_or_insert_with(|| cx.new(|_| FileExplorer::new()))
                .clone()
                .into_any_element(),
            Template::KanbanBoard => self
                .kanban_board
                .get_or_insert_with(|| cx.new(|_| KanbanBoard::new()))
                .clone()
                .into_any_element(),
            Template::Login => self.login(cx),
            Template::LoginCard => self
                .login_card
                .get_or_insert_with(|| cx.new(|_| LoginPage::card()))
                .clone()
                .into_any_element(),
            Template::LoginSplit => self
                .login_split
                .get_or_insert_with(|| cx.new(|_| LoginPage::split()))
                .clone()
                .into_any_element(),
            Template::SettingsPanels => self
                .settings_panels
                .get_or_insert_with(|| cx.new(|_| SettingsPanels::new()))
                .clone()
                .into_any_element(),
        }
    }

    fn dashboard(&mut self, narrow: bool, cx: &mut Context<'_, Self>) -> AnyElement {
        let t = cx.tokens();
        let range = self.dash_range.clone();
        let (scale, label) = match range.as_ref() {
            "7d" => (0.24, "vs the previous 7 days"),
            "90d" => (2.9, "vs the previous 90 days"),
            _ => (1.0, "vs the previous 30 days"),
        };
        let stats = [
            (
                "Revenue",
                format!("${}", thousands(48_120.0 * scale)),
                "+12.4%",
                BadgeVariant::Success,
            ),
            (
                "Orders",
                thousands(1_284.0 * scale),
                "+8.1%",
                BadgeVariant::Success,
            ),
            (
                "Visitors",
                thousands(21_904.0 * scale),
                "−2.3%",
                BadgeVariant::Error,
            ),
            (
                "Conversion",
                "5.9%".to_owned(),
                "+0.4 pt",
                BadgeVariant::Success,
            ),
        ];
        let months = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let shift = match range.as_ref() {
            "7d" => 3,
            "90d" => 7,
            _ => 0,
        };
        let base = [
            42.0, 58.0, 51.0, 67.0, 73.0, 62.0, 80.0, 76.0, 88.0, 71.0, 93.0, 85.0_f32,
        ];
        let bars = months.iter().enumerate().map(|(i, month)| {
            let value = base[(i + shift) % base.len()];
            let last = i == months.len() - 1;
            div()
                .flex()
                .flex_col()
                .flex_1()
                .items_center()
                .justify_end()
                .gap(px(t.space.s1))
                .h_full()
                .child(
                    div()
                        .w_full()
                        .h(px(value * 1.6))
                        .rounded_t(px(t.radius.inner))
                        .bg(if last {
                            t.color.accent.hsla()
                        } else {
                            t.color.data_blue_2.hsla()
                        }),
                )
                .child(
                    Text::new(*month)
                        .role(TextRole::Supporting)
                        .color(TextColor::Secondary),
                )
        });
        let orders = [
            (
                "#1043",
                "Ada Lovelace",
                "Paid",
                BadgeVariant::Success,
                "$248.00",
            ),
            (
                "#1042",
                "Alan Turing",
                "Pending",
                BadgeVariant::Warning,
                "$96.50",
            ),
            (
                "#1041",
                "Grace Hopper",
                "Paid",
                BadgeVariant::Success,
                "$1,120.00",
            ),
            (
                "#1040",
                "Linus Torvalds",
                "Refunded",
                BadgeVariant::Neutral,
                "$64.00",
            ),
            (
                "#1039",
                "Margaret Hamilton",
                "Failed",
                BadgeVariant::Error,
                "$310.25",
            ),
        ];
        let products = [
            (
                "Minimalist watch",
                "412 sold",
                "$41,200",
                t.color.background_gray,
            ),
            (
                "Canvas backpack",
                "268 sold",
                "$18,760",
                t.color.background_orange,
            ),
            (
                "Linen throw",
                "190 sold",
                "$11,400",
                t.color.background_green,
            ),
            (
                "Ceramic tumbler",
                "151 sold",
                "$4,530",
                t.color.background_purple,
            ),
        ];
        let nav_selected = self.dash_nav.clone();
        let mut store = SideNavSection::new("Store");
        for (key, label, icon) in [
            ("dashboard", "Dashboard", "search"),
            ("orders", "Orders", "check"),
            ("products", "Products", "info"),
            ("customers", "Customers", "success"),
        ] {
            store = store.child(
                SideNavItem::new(SharedString::from(format!("dash-nav-{key}")), label)
                    .icon_named(icon)
                    .selected(nav_selected == key)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.dash_nav = key.into();
                        cx.notify();
                    }))
                    .when(key == "orders", |item| item.end_content(Badge::new("12"))),
            );
        }
        let mut settings = SideNavSection::new("Settings");
        for (key, label) in [("general", "General"), ("billing", "Billing")] {
            settings = settings.child(
                SideNavItem::new(SharedString::from(format!("dash-nav-{key}")), label)
                    .selected(nav_selected == key)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.dash_nav = key.into();
                        cx.notify();
                    })),
            );
        }
        let card = || Card::new().gap(px(t.space.s3)).min_w_0();
        div()
            .flex()
            .size_full()
            .bg(t.color.background_surface.hsla())
            .child(
                SideNav::new("dash-sidenav")
                    .header(
                        SideNavHeading::new("dash-head", "Acme")
                            .superheading("Store")
                            .icon(brand(&t)),
                    )
                    .child(store)
                    .child(settings)
                    .when(narrow, |nav| nav.collapsed(true).has_collapse_button(false)),
            )
            .child(
                div()
                    .id("dash-main")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.dash_scroll)
                    .contain_scroll(&self.dash_scroll)
                    .restrict_scroll_to_axis()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(t.space.s5))
                            .p(px(t.space.s6))
                            .child(
                                div()
                                    .flex()
                                    .when(narrow, Styled::flex_wrap)
                                    .items_center()
                                    .gap(px(t.space.s3))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .map(|this| {
                                                if narrow { this.w_full() } else { this.flex_1() }
                                            })
                                            .child(Heading::new(2, "Dashboard"))
                                            .child(
                                                Text::new("Welcome back, Ada. Here is how the store is doing.")
                                                    .color(TextColor::Secondary),
                                            ),
                                    )
                                    .child(
                                        SegmentedControl::new("dash-range", "Range")
                                            .size(ElementSize::Sm)
                                            .value(range)
                                            .item(SegmentedControlItem::new("7d", "7 days"))
                                            .item(SegmentedControlItem::new("30d", "30 days"))
                                            .item(SegmentedControlItem::new("90d", "90 days"))
                                            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                                                this.dash_range = value.clone();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("dash-export", "Export")
                                            .variant(ButtonVariant::Primary)
                                            .size(ElementSize::Sm),
                                    ),
                            )
                            .child(
                                div().grid().grid_cols(if narrow { 2 } else { 4 }).gap(px(t.space.s4)).children(
                                    stats.into_iter().map(|(name, value, delta, variant)| {
                                        card()
                                            .gap(px(t.space.s1))
                                            .child(
                                                Text::new(name)
                                                    .role(TextRole::Supporting)
                                                    .color(TextColor::Secondary),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap(px(t.space.s2))
                                                    .child(Heading::new(3, value))
                                                    .child(Badge::new(delta).variant(variant)),
                                            )
                                            .child(
                                                Text::new(label)
                                                    .role(TextRole::Supporting)
                                                    .color(TextColor::Secondary),
                                            )
                                    }),
                                ),
                            )
                            .child(
                                card()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(Heading::new(5, "Revenue"))
                                            .child(
                                                Text::new("Monthly, in thousands of dollars")
                                                    .role(TextRole::Supporting)
                                                    .color(TextColor::Secondary),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_end()
                                            .gap(px(t.space.s2))
                                            .h(px(180.0))
                                            .children(bars),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .when(narrow, Styled::flex_col)
                                    .gap(px(t.space.s4))
                                    .child(
                                        card()
                                            .when(!narrow, Styled::flex_1)
                                            .child(Heading::new(5, "Recent orders"))
                                            .child(
                                                Table::new("dash-orders")
                                                    .density(TableDensity::Compact)
                                                    .columns([
                                                        TableColumn::new("order", "Order"),
                                                        TableColumn::new("customer", "Customer"),
                                                        TableColumn::new("status", "Status"),
                                                        TableColumn::new("amount", "Amount")
                                                            .align(TableColumnAlign::End),
                                                    ])
                                                    .rows(orders.into_iter().map(
                                                        |(id, customer, status, variant, amount)| {
                                                            TableRow::new(id).cells([
                                                                TableCell::text(id),
                                                                TableCell::text(customer),
                                                                TableCell::new(
                                                                    Badge::new(status).variant(variant),
                                                                ),
                                                                TableCell::text(amount),
                                                            ])
                                                        },
                                                    )),
                                            ),
                                    )
                                    .child(
                                        card()
                                            .when(!narrow, |this| this.w(px(320.0)))
                                            .flex_none()
                                            .child(Heading::new(5, "Top products"))
                                            .child(List::new("dash-products").items(products.into_iter().map(
                                                |(name, sold, revenue, hue)| {
                                                    ListItem::new(
                                                        SharedString::from(format!("dash-product-{name}")),
                                                        name,
                                                    )
                                                    .description(sold)
                                                    .start_content(
                                                        div()
                                                            .size(px(32.0))
                                                            .rounded(px(t.radius.inner))
                                                            .bg(hue.hsla()),
                                                    )
                                                    .end_content(Text::new(revenue).role(TextRole::Label))
                                                },
                                            ))),
                                    ),
                            ),
                    )
                    .show_scrollbar(&self.dash_scroll),
            )
            .into_any_element()
    }

    fn login(&mut self, cx: &mut Context<'_, Self>) -> AnyElement {
        let t = cx.tokens();
        let signed_in = self.login_signed_in;
        let form = div()
            .flex()
            .flex_col()
            .gap(px(t.space.s4))
            .w(px(360.0))
            .child(brand(&t))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(t.space.s1))
                    .child(Heading::new(2, "Welcome back"))
                    .child(Text::new("Sign in to your Acme account.").color(TextColor::Secondary)),
            )
            .when(signed_in, |this| {
                this.child(Banner::new(
                    "login-banner",
                    BannerStatus::Success,
                    format!("Signed in as {}.", self.login_email),
                ))
            })
            .child(
                TextInput::new("login-email", "Email")
                    .placeholder("you@example.com")
                    .value(self.login_email.clone())
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.login_email = value.clone();
                        cx.notify();
                    })),
            )
            .child(
                TextInput::new("login-password", "Password")
                    .masked(true)
                    .placeholder("At least 8 characters")
                    .value(self.login_password.clone())
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.login_password = value.clone();
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        Checkbox::new("login-remember", "Remember me")
                            .checked(self.login_remember)
                            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                this.login_remember = *checked;
                                cx.notify();
                            })),
                    )
                    .child(
                        Link::new("login-forgot", "Forgot password?").href("https://example.com"),
                    ),
            )
            .child(
                Button::new("login-submit", "Sign in")
                    .variant(ButtonVariant::Primary)
                    .w_full()
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.login_signed_in = true;
                        cx.notify();
                    })),
            )
            .child(Divider::horizontal().label("or"))
            .child(Button::new("login-github", "Continue with GitHub").w_full())
            .child(
                div()
                    .flex()
                    .justify_center()
                    .gap(px(t.space.s1))
                    .child(Text::new("New to Acme?").color(TextColor::Secondary))
                    .child(
                        Link::new("login-signup", "Create an account").href("https://example.com"),
                    ),
            );
        div()
            .flex()
            .size_full()
            .bg(t.color.background_body.hsla())
            .child(
                div()
                    .flex()
                    .flex_none()
                    .w(px(560.0))
                    .items_center()
                    .justify_center()
                    .p(px(t.space.s8))
                    .child(form),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .justify_end()
                    .gap(px(t.space.s4))
                    .m(px(t.space.s4))
                    .p(px(t.space.s10))
                    .rounded(px(t.radius.page.max(t.radius.container)))
                    .bg(linear_gradient(
                        160.0,
                        linear_color_stop(t.color.background_blue.hsla(), 0.0),
                        linear_color_stop(t.color.background_purple.hsla(), 1.0),
                    ))
                    .child(Blockquote::new().child(
                        "We moved our desktop app to these components in a week. Every theme just worked.",
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(t.space.s3))
                            .child(Avatar::new("login-avatar").name("Grace Hopper"))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(Text::new("Grace Hopper").role(TextRole::Label))
                                    .child(
                                        Text::new("Head of design, Acme")
                                            .role(TextRole::Supporting)
                                            .color(TextColor::Secondary),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }
}
