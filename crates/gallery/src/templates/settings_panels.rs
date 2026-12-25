//! Astryx's `settings-sidebar` page template, "Settings Panels": sections of
//! an account's settings beside their list, with rows edited in place. The
//! texts are the template's own
//! (`packages/cli/assets/templates/pages/settings-sidebar` in Astryx's
//! repository).

use gpui_asterism::{prelude::FluentBuilder as _, *};

use super::{demo, icons};

/// Where the list and a section no longer fit side by side.
const NARROW: Pixels = px(768.0);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Personal,
    Security,
    Privacy,
    Languages,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Self::Personal => "Personal info",
            Self::Security => "Login & security",
            Self::Privacy => "Privacy",
            Self::Languages => "Languages & currency",
        }
    }
}

/// The list: a label, its icon, and the section it opens if the template has
/// one.
const NAV: [(&str, &[u8], Option<Section>); 8] = [
    ("Personal information", icons::USER, Some(Section::Personal)),
    ("Login & security", icons::LOCK, Some(Section::Security)),
    ("Privacy", icons::SHIELD, Some(Section::Privacy)),
    ("Notifications", icons::BELL, None),
    ("Taxes", icons::DOCUMENT, None),
    ("Payments", icons::CREDIT_CARD, None),
    (
        "Languages & currency",
        icons::GLOBE,
        Some(Section::Languages),
    ),
    ("Travel for work", icons::BRIEFCASE, None),
];

/// The personal details edited in place, with what they hold at first.
const DETAILS: [(&str, &str); 7] = [
    ("Legal name", "Alex Johnson"),
    ("Preferred first name", ""),
    ("Email address", "a***n@example.com"),
    ("Phone number", "+1 ***-***-0123"),
    ("Residential address", ""),
    ("Mailing address", ""),
    ("Emergency contact", "Provided"),
];

/// How many of them come before the identity verification.
const BEFORE_IDENTITY: usize = 4;

type Choice = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// The settings chosen from a list: the row's label, the field's, and the
/// options.
const CHOICES: [Choice; 3] = [
    (
        "Preferred language",
        "Language",
        &[
            ("en-CA", "English (Canada)"),
            ("en-US", "English (US)"),
            ("fr", "French"),
            ("es", "Spanish"),
            ("de", "German"),
            ("ja", "Japanese"),
        ],
    ),
    (
        "Preferred currency",
        "Currency",
        &[
            ("CAD", "Canadian dollar (CAD)"),
            ("USD", "US dollar (USD)"),
            ("EUR", "Euro (EUR)"),
            ("GBP", "British pound (GBP)"),
            ("JPY", "Japanese yen (JPY)"),
        ],
    ),
    (
        "Time zone",
        "Time zone",
        &[
            ("ET", "(GMT-05:00) Eastern Time (US & Canada)"),
            ("CT", "(GMT-06:00) Central Time (US & Canada)"),
            ("MT", "(GMT-07:00) Mountain Time (US & Canada)"),
            ("PT", "(GMT-08:00) Pacific Time (US & Canada)"),
            ("UTC", "(GMT+00:00) UTC"),
            ("GMT+1", "(GMT+01:00) London"),
        ],
    ),
];

const READ_RECEIPTS: usize = 0;
const SEARCH_ENGINES: usize = 1;
const REVIEWS: std::ops::Range<usize> = 2..6;
const AI_FEATURES: usize = 6;

/// The switches of the privacy section.
const SWITCHES: [(&str, &str); 7] = [
    ("Show people when I've read their messages.", ""),
    (
        "Include my listing(s) in search engines",
        "Turning this on means search engines, like Google, will display your listing page(s) in \
         search results.",
    ),
    ("Show my home city and country", "Ex: City and country"),
    ("Show my trip type", "Ex: Stayed with kids or pets"),
    (
        "Show my length of stay",
        "Ex: A few nights, about a week, etc.",
    ),
    (
        "Show my booked services",
        "Ex: Gourmet brunch or tasting menu",
    ),
    (
        "Help improve AI-powered features",
        "When this is on, we use your data to develop and improve AI models.",
    ),
];

type Details = [SharedString; DETAILS.len()];
type Choices = [SharedString; CHOICES.len()];

pub(crate) struct SettingsPanels {
    section: Section,
    /// In a narrow window, whether the section shows in place of the list.
    drilled: bool,
    tab: SharedString,
    /// The label of the row being edited.
    editing: Option<&'static str>,
    details: Details,
    choices: Choices,
    /// What they held before the edit that is not saved yet.
    unsaved: Option<(Details, Choices)>,
    switches: [bool; SWITCHES.len()],
    /// How wide the page was last painted.
    width: Pixels,
}

impl SettingsPanels {
    pub(crate) fn new() -> Self {
        Self {
            section: Section::Personal,
            drilled: false,
            tab: "login".into(),
            editing: None,
            details: DETAILS.map(|(_, value)| value.into()),
            choices: CHOICES.map(|(_, _, options)| options[0].0.into()),
            unsaved: None,
            switches: [true; SWITCHES.len()],
            width: px(1280.0),
        }
    }

    /// Edits the row labelled `editing`, or none. A row left without saving
    /// gets back what it held, where the template keeps what was typed.
    fn edit(&mut self, editing: Option<&'static str>) {
        if let Some((details, choices)) = self.unsaved.take() {
            self.details = details;
            self.choices = choices;
        }
        self.editing = editing;
        if editing.is_some() {
            self.unsaved = Some((self.details.clone(), self.choices.clone()));
        }
    }

    fn is_narrow(&self) -> bool {
        self.width <= NARROW
    }

    fn nav(&self, cx: &mut Context<'_, Self>) -> Stack {
        let t = cx.tokens();
        let narrow = self.is_narrow();
        let items = NAV.into_iter().map(|(label, icon, section)| {
            ListItem::new(label, label)
                .start_content(Icon::svg(icon))
                .when(narrow, |item| {
                    item.end_content(
                        Icon::new(IconName::ChevronRight)
                            .size(IconSize::Sm)
                            .color(IconColor::Secondary),
                    )
                })
                .selected(!narrow && section == Some(self.section))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let Some(section) = section else {
                        demo(format!("Demo: {label} settings would open here"), cx);
                        return;
                    };
                    this.edit(None);
                    this.section = section;
                    this.drilled = true;
                    cx.notify();
                }))
        });
        VStack::new()
            .gap(SpacingStep::S4)
            .py(px(t.space.s4))
            .px(px(t.space.s3))
            .child(Heading::new(2, "Account settings").mx(px(t.space.s4)))
            .child(
                List::new("sections")
                    .density(ListDensity::Spacious)
                    .items(items),
            )
            .child(Divider::horizontal())
            .child(
                List::new("tools").density(ListDensity::Spacious).item(
                    ListItem::new("hosting", "Professional hosting tools")
                        .start_content(Icon::svg(icons::WRENCH))
                        .on_click(|_, _, cx| {
                            demo("Demo: professional hosting tools would open here", cx);
                        }),
                ),
            )
    }

    /// A row that shows a setting, or `field` while it is edited.
    fn editable(
        &self,
        label: &'static str,
        value: SharedString,
        field: impl IntoElement,
        cx: &mut Context<'_, Self>,
    ) -> Stack {
        let t = cx.tokens();
        let edit = |editing: Option<&'static str>| {
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.edit(editing);
                cx.notify();
            })
        };
        let save = cx.listener(|this, _: &ClickEvent, _, cx| {
            this.unsaved = None;
            this.edit(None);
            cx.notify();
        });
        let row = if self.editing == Some(label) {
            VStack::new()
                .gap(SpacingStep::S4)
                .py(px(t.space.s4))
                .child(strong(label))
                .child(field)
                .child(
                    HStack::new()
                        .gap(SpacingStep::S2)
                        .child(
                            Button::new("save", "Save")
                                .variant(ButtonVariant::Primary)
                                .on_click(save),
                        )
                        .child(
                            Button::new("cancel", "Cancel")
                                .variant(ButtonVariant::Ghost)
                                .on_click(edit(None)),
                        ),
                )
        } else {
            info_row(label, value, cx).child(
                Link::new((ElementId::from(label), "edit"), "Edit").on_click(edit(Some(label))),
            )
        };
        VStack::new().child(row).child(Divider::horizontal())
    }

    fn personal(&self, cx: &mut Context<'_, Self>) -> Stack {
        let details = |range: std::ops::Range<usize>, cx: &mut Context<'_, Self>| {
            range
                .map(|ix| {
                    let label = DETAILS[ix].0;
                    let value = self.details[ix].clone();
                    let shown = if value.is_empty() {
                        "Not provided".into()
                    } else {
                        value.clone()
                    };
                    let field = TextInput::new(label, label)
                        .label_hidden(true)
                        .value(value)
                        .on_change(cx.listener(move |this, value: &SharedString, _, cx| {
                            this.details[ix] = value.clone();
                            cx.notify();
                        }));
                    self.editable(label, shown, field, cx)
                })
                .collect::<Vec<_>>()
        };
        VStack::new()
            .gap(SpacingStep::S6)
            .child(
                VStack::new()
                    .children(details(0..BEFORE_IDENTITY, cx))
                    .child(info_row("Identity verification", "Verified", cx))
                    .child(Divider::horizontal())
                    .children(details(BEFORE_IDENTITY..DETAILS.len(), cx)),
            )
            .child(
                Card::new().padding(cx.tokens().space.s4).child(
                    VStack::new()
                        .gap(SpacingStep::S4)
                        .child(explained(
                            icons::LOCK,
                            "Why isn't my info shown here?",
                            "We're hiding some account details to protect your identity.",
                            cx,
                        ))
                        .child(Divider::horizontal())
                        .child(explained(
                            icons::PENCIL,
                            "Which details can be edited?",
                            "Contact info and personal details can be edited. If this info was \
                             used to verify your identity, you'll need to get verified again the \
                             next time you book—or to continue hosting.",
                            cx,
                        ))
                        .child(Divider::horizontal())
                        .child(explained(
                            icons::SHARE,
                            "What info is shared with others?",
                            "We only release contact information after a reservation is confirmed.",
                            cx,
                        )),
                ),
            )
    }

    fn security(&self, cx: &mut Context<'_, Self>) -> Stack {
        VStack::new()
            .gap(SpacingStep::S6)
            .child(
                TabList::new("tabs")
                    .value(self.tab.clone())
                    .divider(true)
                    .tab(Tab::new("login", "Login"))
                    .tab(Tab::new("shared", "Shared access"))
                    .on_change(cx.listener(|this, tab: &SharedString, _, cx| {
                        this.tab = tab.clone();
                        cx.notify();
                    })),
            )
            .child(if self.tab == "login" {
                login(cx)
            } else {
                shared_access(cx)
            })
    }

    fn switch(&self, ix: usize, cx: &mut Context<'_, Self>) -> Switch {
        let (label, description) = SWITCHES[ix];
        Switch::new(label, label)
            .when(!description.is_empty(), |this| {
                this.description(description)
            })
            .label_position(SwitchLabelPosition::Start)
            .label_spacing(SwitchLabelSpacing::Spread)
            .checked(self.switches[ix])
            .on_change(cx.listener(move |this, on: &bool, _, cx| {
                this.switches[ix] = *on;
                cx.notify();
            }))
    }

    fn privacy(&self, cx: &mut Context<'_, Self>) -> Stack {
        let block = px(cx.tokens().space.s4);
        VStack::new()
            .gap(SpacingStep::S8)
            .child(
                VStack::new()
                    .child(Heading::new(3, "Messages"))
                    .child(
                        VStack::new()
                            .py(block)
                            .child(self.switch(READ_RECEIPTS, cx)),
                    )
                    .child(
                        HStack::new()
                            .h_align(StackAlign::Between)
                            .v_align(StackAlign::Center)
                            .py(block)
                            .child(strong("Blocked people"))
                            .child(action("View")),
                    )
                    .child(Divider::horizontal()),
            )
            .child(
                VStack::new()
                    .child(Heading::new(3, "Listings"))
                    .child(
                        VStack::new()
                            .py(block)
                            .child(self.switch(SEARCH_ENGINES, cx)),
                    )
                    .child(Divider::horizontal()),
            )
            .child(
                VStack::new()
                    .gap(SpacingStep::S4)
                    .child(Heading::new(3, "Reviews"))
                    .child(with_link(
                        "Choose what's shared when you write a review.",
                        "Learn more",
                    ))
                    .child(
                        VStack::new()
                            .gap(SpacingStep::S4)
                            .children(REVIEWS.map(|ix| self.switch(ix, cx))),
                    )
                    .child(Divider::horizontal()),
            )
            .child(
                VStack::new()
                    .gap(SpacingStep::S4)
                    .child(Heading::new(3, "Data privacy"))
                    .child(request("Request my personal data", "Request"))
                    .child(self.switch(AI_FEATURES, cx))
                    .child(request("Delete my account", "Delete"))
                    .child(
                        Card::new().variant(CardVariant::Muted).child(
                            HStack::new()
                                .gap(SpacingStep::S4)
                                .v_align(StackAlign::Start)
                                .child(icon_box(icons::SHIELD, cx))
                                .child(
                                    VStack::new()
                                        .gap(SpacingStep::S1)
                                        .min_w_0()
                                        .child(
                                            Text::new("Committed to privacy")
                                                .weight(TextWeight::Bold),
                                        )
                                        .child(
                                            with_link(
                                                "We're committed to keeping your data protected. \
                                                 See details in our",
                                                "Privacy Policy",
                                            )
                                            .text("."),
                                        ),
                                ),
                        ),
                    ),
            )
    }

    fn languages(&self, cx: &mut Context<'_, Self>) -> Stack {
        let rows: Vec<_> = CHOICES
            .into_iter()
            .enumerate()
            .map(|(ix, (row, label, options))| {
                let value = self.choices[ix].clone();
                let shown = options
                    .iter()
                    .find(|(key, _)| value == *key)
                    .map_or_else(|| value.clone(), |(_, name)| (*name).into());
                let field = options
                    .iter()
                    .fold(Selector::new(label, label), |field, &(key, name)| {
                        field.option(SelectorOption::new(key, name))
                    })
                    .label_hidden(true)
                    .size(ElementSize::Lg)
                    .value(value)
                    .on_change(cx.listener(move |this, value: &SharedString, _, cx| {
                        this.choices[ix] = value.clone();
                        cx.notify();
                    }));
                self.editable(row, shown, field, cx)
            })
            .collect();
        VStack::new().children(rows)
    }

    /// The section's title, beside a way back where the list is not shown.
    fn title(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let title = Heading::new(2, self.section.title());
        if !self.is_narrow() {
            return title.mb(px(cx.tokens().space.s6)).into_any_element();
        }
        Toolbar::new("back", "Back to Account settings")
            .gap(cx.tokens().space.s2)
            .start(
                IconButton::new(
                    "to-list",
                    "Back to Account settings",
                    Icon::svg(icons::ARROW_LEFT).size(IconSize::Sm),
                )
                .variant(ButtonVariant::Ghost)
                .size(ElementSize::Sm)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.drilled = false;
                    cx.notify();
                })),
            )
            .start(title)
            .into_any_element()
    }
}

impl Render for SettingsPanels {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let page = cx.entity();
        div()
            .size_full()
            .bg(cx.tokens().color.background_surface.hsla())
            .child(container_query(move |size, _, cx| {
                page.update(cx, |page, cx| {
                    page.width = size.width;
                    div().size_full().child(page.layout(cx))
                })
            }))
    }
}

impl SettingsPanels {
    fn layout(&self, cx: &mut Context<'_, Self>) -> Layout {
        let t = cx.tokens();
        let narrow = self.is_narrow();
        let layout = if narrow && !self.drilled {
            Layout::new().content(
                LayoutContent::new()
                    .id("list")
                    .padding(t.space.s2)
                    .child(self.nav(cx)),
            )
        } else {
            let section = match self.section {
                Section::Personal => self.personal(cx),
                Section::Security => self.security(cx),
                Section::Privacy => self.privacy(cx),
                Section::Languages => self.languages(cx),
            };
            Layout::new()
                .content_width(px(1200.0))
                .when(!narrow, |this| {
                    this.start(
                        LayoutPanel::new()
                            .has_divider(true)
                            .padding(0.0)
                            .child(self.nav(cx)),
                    )
                })
                .content(
                    LayoutContent::new()
                        // Each section opens at its top.
                        .id(self.section.title())
                        .padding(t.space.s4)
                        .child(self.title(cx))
                        .child(section),
                )
        };
        layout.height(LayoutHeight::Fill)
    }
}

fn strong(text: &'static str) -> Text {
    Text::new(text).weight(TextWeight::Semibold)
}

fn secondary(text: impl Into<SharedString>) -> Text {
    Text::new(text)
        .role(TextRole::Supporting)
        .color(TextColor::Secondary)
}

/// A setting's name over its value, with room for a link at the end.
fn info_row(label: &'static str, value: impl Into<SharedString>, cx: &App) -> Stack {
    HStack::new()
        .h_align(StackAlign::Between)
        .v_align(StackAlign::Start)
        .py(px(cx.tokens().space.s4))
        .child(
            VStack::new()
                .min_w_0()
                .child(strong(label))
                .child(secondary(value)),
        )
}

/// A link that does nothing in the template, so its id is its text.
fn action(text: &'static str) -> Link {
    Link::new(text, text).on_click(move |_, _, cx| demo(format!("Demo: {text} would act here"), cx))
}

/// `text` with a link after it.
fn with_link(text: &'static str, link: &'static str) -> Text {
    secondary(text)
        .text(" ")
        .link(action(link).role(TextRole::Supporting))
}

fn icon_box(icon: &'static [u8], cx: &App) -> Center {
    let t = cx.tokens();
    Center::new()
        .size(px(48.0))
        .flex_none()
        .rounded(px(t.radius.container))
        .bg(t.color.background_surface.hsla())
        .child(Icon::svg(icon))
}

fn explained(icon: &'static [u8], title: &'static str, text: &'static str, cx: &App) -> Stack {
    HStack::new()
        .gap(SpacingStep::S3)
        .v_align(StackAlign::Start)
        .child(icon_box(icon, cx))
        .child(
            VStack::new()
                .min_w_0()
                .child(strong(title))
                .child(secondary(text)),
        )
}

fn request(text: &'static str, link: &'static str) -> Card {
    Card::new().child(
        HStack::new()
            .h_align(StackAlign::Between)
            .v_align(StackAlign::Center)
            .child(Text::new(text))
            .child(action(link)),
    )
}

/// A titled group of rows, ruled above each.
fn group(title: &'static str) -> Stack {
    VStack::new()
        .child(Heading::new(3, title))
        .child(Divider::horizontal())
}

fn login(cx: &App) -> Stack {
    let block = px(cx.tokens().space.s4);
    let device = |label: &'static str, seen: &'static str, current: bool| {
        HStack::new()
            .id(label)
            .gap(SpacingStep::S3)
            .v_align(StackAlign::Start)
            .py(block)
            .child(Icon::svg(icons::DESKTOP))
            .child(
                StackItem::new().size(StackItemSize::Fill).child(
                    VStack::new()
                        .child(
                            HStack::new()
                                .gap(SpacingStep::S2)
                                .v_align(StackAlign::Center)
                                .child(strong(label))
                                .when(current, |this| this.child(Badge::new("CURRENT SESSION"))),
                        )
                        .child(secondary(seen)),
                ),
            )
            .when(!current, |this| this.child(action("Log out")))
    };
    VStack::new()
        .gap(SpacingStep::S8)
        .child(
            group("Login")
                .child(info_row("Password", "Not created", cx).child(action("Create")))
                .child(Divider::horizontal()),
        )
        .child(
            group("Social accounts")
                .child(info_row("Google", "Connected", cx).child(action("Disconnect")))
                .child(Divider::horizontal()),
        )
        .child(
            group("Device history")
                .child(device(
                    "OS X 10.15.7 · Chrome",
                    "McKinney, Texas · March 30, 2026 at 19:31",
                    true,
                ))
                .child(device("Session", "August 9, 2023 at 04:19", false))
                .child(device(
                    "OS X 10.15.7 · unknown",
                    "Sunnyvale, California · April 14, 2023 at 17:47",
                    false,
                ))
                .child(Divider::horizontal()),
        )
        .child(
            group("Account")
                .child(
                    info_row(
                        "Deactivate your account",
                        "This action cannot be undone",
                        cx,
                    )
                    .child(action("Deactivate")),
                )
                .child(Divider::horizontal()),
        )
}

fn shared_access(cx: &App) -> Stack {
    let secondary = |text: &'static str| Text::new(text).color(TextColor::Secondary);
    VStack::new()
        .gap(SpacingStep::S8)
        .child(
            VStack::new()
                .gap(SpacingStep::S2)
                .child(Heading::new(3, "Shared access"))
                .child(Divider::horizontal())
                .child(secondary(
                    "Review each request carefully before approving access. We'll email your \
                     employee or co-worker a 4-digit code that lets them log into your account \
                     with their trusted device.",
                )),
        )
        .child(
            Card::new().variant(CardVariant::Muted).child(
                HStack::new()
                    .gap(SpacingStep::S4)
                    .v_align(StackAlign::Start)
                    .child(icon_box(icons::LOCK, cx))
                    .child(
                        VStack::new()
                            .gap(SpacingStep::S1)
                            .min_w_0()
                            .child(
                                Text::new("Adding devices from people you trust")
                                    .weight(TextWeight::Bold),
                            )
                            .child(secondary(
                                "When you approve a request, you grant someone full access to \
                                 your account. They'll be able to change reservations and send \
                                 messages on your behalf.",
                            )),
                    ),
            ),
        )
}
