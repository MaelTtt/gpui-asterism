//! Astryx's `contact-form` page template, "Contact Form": one column of
//! fields of every kind, checked when it is sent. The texts are the
//! template's own (`packages/cli/assets/templates/pages/contact-form` in
//! Astryx's repository).

use gpui_asterism::{prelude::FluentBuilder as _, *};

use super::{demo, icons};

const GOALS: [&str; 10] = [
    "Brand Awareness",
    "Product Sampling",
    "Product Launch",
    "Event Promotion",
    "Retail / In-Store",
    "Trade Show",
    "Influencer Activation",
    "Community Building",
    "Seasonal Campaign",
    "Other",
];

const LAUNCHES: [&str; 5] = [
    "Within 30 days",
    "1–3 months",
    "3–6 months",
    "6–12 months",
    "12+ months",
];

const BUDGETS: [&str; 5] = [
    "Under $5K/mo",
    "$5K–$15K/mo",
    "$15K–$50K/mo",
    "$50K–$100K/mo",
    "$100K+/mo",
];

const WHY_US: [(&[u8], &str, &str); 3] = [
    (
        icons::ROCKET,
        "We move fast for you",
        "We cut through the noise and get straight to the work.",
    ),
    (
        icons::ADJUSTMENTS,
        "We build around you",
        "We tailor everything to what you're trying to achieve.",
    ),
    (
        icons::RAISED_HAND,
        "We show up for you",
        "A dedicated team that knows your brand and wants to win.",
    ),
];

/// The most the form is wide.
const FORM_WIDTH: Pixels = px(800.0);

/// The answers written or chosen, by the id of their field.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    Name,
    Email,
    Company,
    Phone,
    Launch,
    Budget,
    HeardFrom,
    Message,
}

#[derive(Default)]
pub(crate) struct ContactForm {
    answers: [SharedString; 8],
    goals: Vec<&'static str>,
    decides: bool,
    sent: bool,
}

impl ContactForm {
    fn answer(&self, answer: Answer) -> SharedString {
        self.answers[answer as usize].clone()
    }

    /// Stores what a field reports.
    fn store(
        answer: Answer,
        cx: &Context<'_, Self>,
    ) -> impl Fn(&SharedString, &mut Window, &mut App) + 'static {
        cx.listener(move |this, value: &SharedString, _, cx| {
            this.answers[answer as usize] = value.clone();
            cx.notify();
        })
    }

    /// What is wrong with a required field left empty, once sent.
    fn missing(&self, answer: Answer) -> Option<InputStatus> {
        (self.sent && self.answers[answer as usize].trim().is_empty())
            .then(|| InputStatus::error("Required"))
    }

    fn input(
        &self,
        answer: Answer,
        label: &'static str,
        placeholder: &'static str,
        cx: &Context<'_, Self>,
    ) -> TextInput {
        TextInput::new(label, label)
            .placeholder(placeholder)
            .value(self.answer(answer))
            .when_some(self.missing(answer), TextInput::status)
            .on_change(Self::store(answer, cx))
    }

    fn selector(
        &self,
        answer: Answer,
        label: &'static str,
        placeholder: &'static str,
        options: [&'static str; 5],
        cx: &Context<'_, Self>,
    ) -> Selector {
        Selector::new(label, label)
            .placeholder(placeholder)
            .options(options)
            .value(self.answer(answer))
            .when_some(self.missing(answer), Selector::status)
            .on_change(Self::store(answer, cx))
    }

    fn details(&self, cx: &Context<'_, Self>) -> Stack {
        let row = |id: &'static str| {
            Grid::new(id)
                .columns(GridColumns::min_width(260.0))
                .gap(SpacingStep::S4)
        };
        VStack::new()
            .gap(SpacingStep::S5)
            .child(
                row("who")
                    .child(self.input(Answer::Name, "Full Name", "Full Name", cx))
                    .child(self.input(Answer::Email, "Email", "you@company.com", cx)),
            )
            .child(
                row("where")
                    .child(self.input(Answer::Company, "Company", "Company", cx))
                    .child(self.input(Answer::Phone, "Phone", "Phone number", cx)),
            )
    }

    fn goals(&self, cx: &Context<'_, Self>) -> Stack {
        VStack::new()
            .gap(SpacingStep::S2)
            .child(
                Text::new("What are you going for?")
                    .role(TextRole::Label)
                    .color(TextColor::Secondary),
            )
            .child(
                HStack::new()
                    .gap(SpacingStep::S2)
                    .wrap(StackWrap::Wrap)
                    .children(GOALS.map(|goal| {
                        Token::new(goal, goal)
                            .when(self.goals.contains(&goal), |this| {
                                this.color(TokenColor::Blue)
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                match this.goals.iter().position(|chosen| *chosen == goal) {
                                    Some(at) => _ = this.goals.remove(at),
                                    None => this.goals.push(goal),
                                }
                                cx.notify();
                            }))
                    })),
            )
            .when(self.sent && self.goals.is_empty(), |this| {
                this.child(Banner::new(
                    "goals",
                    BannerStatus::Error,
                    "Pick at least one",
                ))
            })
    }

    fn project(&self, cx: &Context<'_, Self>) -> Stack {
        VStack::new()
            .gap(SpacingStep::S5)
            .child(self.goals(cx))
            .child(self.selector(
                Answer::Launch,
                "When are you thinking?",
                "When are you thinking of launching?",
                LAUNCHES,
                cx,
            ))
            .child(self.selector(
                Answer::Budget,
                "Ballpark budget?",
                "What's your rough monthly budget?",
                BUDGETS,
                cx,
            ))
            .child(
                RadioList::new("heard-from", "How did you hear about us?")
                    .value(self.answer(Answer::HeardFrom))
                    .item(RadioListItem::new("social", "Social media"))
                    .item(RadioListItem::new("word-of-mouth", "Word of mouth"))
                    .item(RadioListItem::new("search", "Search engine"))
                    .item(RadioListItem::new("event", "Event or conference"))
                    .item(RadioListItem::new("other", "Other"))
                    .on_change(Self::store(Answer::HeardFrom, cx)),
            )
            .child(
                TextArea::new("message", "Anything else?")
                    .placeholder("Tell us whatever else is on your mind...")
                    .value(self.answer(Answer::Message))
                    .on_change(Self::store(Answer::Message, cx)),
            )
            .child(
                Checkbox::new("decides", "I'm a budget decision-maker")
                    .checked(self.decides)
                    .on_change(cx.listener(|this, checked: &bool, _, cx| {
                        this.decides = *checked;
                        cx.notify();
                    })),
            )
    }
}

fn header() -> Stack {
    VStack::new()
        .gap(SpacingStep::S2)
        .h_align(StackAlign::Center)
        .child(
            Text::new("Let's work together")
                .role(TextRole::Display1)
                .weight(TextWeight::Bold)
                .heading(1),
        )
        .child(
            Text::new("Tell us a bit about what you're working on — we'd love to help.")
                .color(TextColor::Secondary),
        )
}

fn why_us() -> Grid {
    Grid::new("why-us")
        .columns(GridColumns::min_width(200.0))
        .gap(SpacingStep::S4)
        .children(WHY_US.map(|(icon, title, description)| {
            Card::new().child(
                VStack::new()
                    .gap(SpacingStep::S3)
                    .child(Icon::svg(icon).size(IconSize::Lg).color(IconColor::Accent))
                    .child(
                        VStack::new()
                            .gap(SpacingStep::S1)
                            .child(Text::new(title).weight(TextWeight::Bold))
                            .child(Text::new(description).role(TextRole::Supporting)),
                    ),
            )
        }))
}

fn privacy() -> Text {
    Text::new("By submitting you agree to our ")
        .role(TextRole::Supporting)
        .link(
            Link::new("privacy", "Privacy Policy")
                .role(TextRole::Supporting)
                .on_click(|_, _, cx| demo("Demo: the Privacy Policy would open here", cx)),
        )
        .text(".")
}

impl Render for ContactForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let t = cx.tokens();
        let form = VStack::new()
            .gap(SpacingStep::S6)
            .child(header())
            .child(why_us())
            .child(self.details(cx))
            .child(Divider::horizontal())
            .child(self.project(cx))
            .child(
                VStack::new()
                    .gap(SpacingStep::S3)
                    .child(
                        Button::new("submit", "Submit")
                            .variant(ButtonVariant::Primary)
                            .size(ElementSize::Lg)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sent = true;
                                cx.notify();
                            })),
                    )
                    .child(HStack::new().h_align(StackAlign::Center).child(privacy())),
            );
        div().size_full().bg(t.color.background_body.hsla()).child(
            VStack::new()
                .size_full()
                .h_align(StackAlign::Center)
                .scrollable("page")
                .child(
                    Section::new()
                        .variant(SectionVariant::Section)
                        .padding(SpacingStep::S6)
                        .padding_block(SpacingStep::S10)
                        .w_full()
                        .max_w(FORM_WIDTH)
                        .flex_none()
                        .child(form),
                ),
        )
    }
}
