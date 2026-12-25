//! Astryx's `login-card` and `login-split` page templates, "Login Card" and
//! "Login Split": the same sign-in form in a centered card, or beside a
//! cover. The texts and the brand marks are the templates' own
//! (`packages/cli/assets/templates/pages/{login-card,login-split}` in
//! Astryx's repository); the cover is ours, where theirs is a photograph.

use std::{
    sync::{Arc, LazyLock},
    time::Duration,
};

use gpui_asterism::{prelude::FluentBuilder as _, *};

use super::{demo, icons};

/// How long the pretend sign-in takes.
const SIGN_IN: Duration = Duration::from_secs(2);

/// The most the card and the split are wide.
const CARD_WIDTH: Pixels = px(400.0);
const SPLIT_WIDTH: Pixels = px(1000.0);

/// The least a column of the split is wide.
const COLUMN_WIDTH: f32 = 240.0;

/// The cover's width over its height.
const COVER_RATIO: f32 = 0.75;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Card,
    Split,
}

pub(crate) struct LoginPage {
    look: Look,
    email: SharedString,
    password: SharedString,
    failed: bool,
    signing_in: Option<Task<()>>,
    signed_in: bool,
}

impl LoginPage {
    fn new(look: Look) -> Self {
        Self {
            look,
            email: SharedString::default(),
            password: SharedString::default(),
            failed: false,
            signing_in: None,
            signed_in: false,
        }
    }

    pub(crate) fn card() -> Self {
        Self::new(Look::Card)
    }

    pub(crate) fn split() -> Self {
        Self::new(Look::Split)
    }

    /// As the templates do: without an email or a password it fails, else
    /// the card finds the password wrong and the split lets anyone in.
    fn sign_in(&mut self, cx: &mut Context<'_, Self>) {
        self.failed = self.email.is_empty() || self.password.is_empty();
        if !self.failed {
            self.signing_in = Some(cx.spawn(async move |page, cx| {
                cx.background_executor().timer(SIGN_IN).await;
                // The page may be gone.
                _ = page.update(cx, |page, cx| {
                    page.signing_in = None;
                    match page.look {
                        Look::Card => page.failed = true,
                        Look::Split => page.signed_in = true,
                    }
                    cx.notify();
                });
            }));
        }
        cx.notify();
    }

    fn fields(&self, forgot: &'static str, cx: &mut Context<'_, Self>) -> Stack {
        let password = TextInput::new("password", "Password")
            .label_hidden(true)
            .placeholder("Enter your password")
            .masked(true)
            .size(ElementSize::Lg)
            .value(self.password.clone())
            .when(self.failed, |this| {
                this.status(InputStatus::error("Incorrect password. Try again."))
            })
            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.password = value.clone();
                this.failed = false;
                cx.notify();
            }));
        VStack::new()
            .gap(SpacingStep::S2)
            .child(
                TextInput::new("email", "Email")
                    .label_hidden(true)
                    .placeholder("name@company.com")
                    .size(ElementSize::Lg)
                    .value(self.email.clone())
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.email = value.clone();
                        cx.notify();
                    })),
            )
            .child(
                VStack::new()
                    .gap(SpacingStep::S1)
                    .child(password)
                    .when(self.failed, |this| {
                        this.child(
                            VStack::new().h_align(StackAlign::End).child(
                                link("forgot", forgot)
                                    .size(TextSize::Sm)
                                    .color(TextColor::Secondary),
                            ),
                        )
                    }),
            )
    }

    fn submit(&self, cx: &mut Context<'_, Self>) -> Button {
        Button::new("login", "Login")
            .variant(ButtonVariant::Primary)
            .size(ElementSize::Lg)
            .loading(self.signing_in.is_some())
            .on_click(cx.listener(|this, _, _, cx| this.sign_in(cx)))
    }

    fn in_card(&self, cx: &mut Context<'_, Self>) -> Stack {
        let form = VStack::new()
            .gap(SpacingStep::S4)
            .h_align(StackAlign::Stretch)
            .child(
                VStack::new()
                    .gap(SpacingStep::S1)
                    .h_align(StackAlign::Center)
                    .child(Heading::new(2, "Welcome back").accessibility_level(1))
                    .child(
                        Text::new("Sign in to your account")
                            .color(TextColor::Secondary)
                            .size(TextSize::Sm),
                    ),
            )
            .child(self.fields("Forgot password?", cx))
            .child(self.submit(cx))
            .child(Divider::horizontal().label("Or continue with"))
            .child(
                VStack::new()
                    .gap(SpacingStep::S3)
                    .h_align(StackAlign::Stretch)
                    .child(apple("Login with Apple"))
                    .child(google("Login with Google")),
            )
            .child(VStack::new().h_align(StackAlign::Center).child(sign_up()));
        VStack::new()
            .gap(SpacingStep::S4)
            .h_align(StackAlign::Center)
            .w_full()
            .max_w(CARD_WIDTH)
            .child(
                VStack::new()
                    .gap(SpacingStep::S2)
                    .h_align(StackAlign::Center)
                    .child(Icon::svg(icons::PACKAGE).size(IconSize::Lg))
                    .child(
                        Text::new("Product Inc.")
                            .weight(TextWeight::Bold)
                            .size(TextSize::Lg),
                    ),
            )
            .child(
                Card::new()
                    .padding(cx.tokens().space.s8)
                    .w_full()
                    .child(form),
            )
            .child(
                VStack::new()
                    .h_align(StackAlign::Center)
                    .w_full()
                    .child(terms().justify(TextJustify::Center)),
            )
    }

    fn in_split(&self, page_width: Pixels, cx: &mut Context<'_, Self>) -> Stack {
        let t = cx.tokens();
        let form = VStack::new()
            .gap(SpacingStep::S4)
            .h_align(StackAlign::Stretch)
            .w_full()
            .child(
                VStack::new()
                    .gap(SpacingStep::S1)
                    .child(
                        Text::new("Welcome back")
                            .role(TextRole::Display1)
                            .heading(1),
                    )
                    .child(
                        Text::new("Login to your Product Inc. account")
                            .color(TextColor::Secondary)
                            .size(TextSize::Sm),
                    ),
            )
            .child(self.fields("Forgot your password?", cx))
            .child(self.submit(cx))
            .child(Divider::horizontal().label("Or continue with"))
            .child(
                Grid::new("providers")
                    .columns(2)
                    .gap(SpacingStep::S3)
                    .child(apple("Apple"))
                    .child(google("Google")),
            );
        let form = Section::new()
            .variant(SectionVariant::Transparent)
            .padding(0.0)
            .h_full()
            .child(
                VStack::new()
                    .gap(SpacingStep::S4)
                    .h_full()
                    .child(
                        HStack::new()
                            .gap(SpacingStep::S2)
                            .v_align(StackAlign::Center)
                            .child(Icon::svg(icons::APPS))
                            .child(Text::new("Product Inc.").weight(TextWeight::Bold)),
                    )
                    .child(StackItem::new().size(StackItemSize::Fill).child(
                        Center::new().axis(CenterAxis::Vertical).h_full().child(
                            if self.signed_in {
                                EmptyState::new("You're signed in")
                                    .description("Redirecting to your dashboard…")
                                    .icon(Icon::svg(icons::SUCCESS).size(IconSize::Lg))
                                    .into_any_element()
                            } else {
                                form.into_any_element()
                            },
                        ),
                    ))
                    .when(!self.signed_in, |this| this.child(sign_up())),
            );
        // The cover goes on top where the two do not fit side by side.
        let inside = (page_width - px(2.0 * t.space.s6)).min(SPLIT_WIDTH) - px(2.0 * t.space.s8);
        let stacked = f32::from(inside) < 2.0 * COLUMN_WIDTH + t.space.s8;
        let (form, cover) = (form.into_any_element(), cover(cx).into_any_element());
        let sides = if stacked {
            [cover, form]
        } else {
            [form, cover]
        };
        VStack::new()
            .gap(SpacingStep::S4)
            .w_full()
            .child(
                Card::new()
                    .padding(0.0)
                    .w_full()
                    .max_w(SPLIT_WIDTH)
                    .mx_auto()
                    .child(
                        Grid::new("sides")
                            .columns(GridColumns::min_width(COLUMN_WIDTH).repeat(GridRepeat::Fit))
                            .gap(SpacingStep::S8)
                            .align(GridAlign::Stretch)
                            .p(px(t.space.s8))
                            .children(sides),
                    ),
            )
            .child(VStack::new().h_align(StackAlign::Center).child(terms()))
    }
}

/// The cover, at least as tall as its shape makes it and as the form.
fn cover(cx: &App) -> Div {
    let t = cx.tokens();
    let mut ratio = div().w_full();
    ratio.style().aspect_ratio = Some(COVER_RATIO);
    div()
        .w_full()
        .h_full()
        .rounded(px(t.radius.container))
        .bg(linear_gradient(
            160.0,
            linear_color_stop(t.color.background_blue.hsla(), 0.0),
            linear_color_stop(t.color.background_purple.hsla(), 1.0),
        ))
        .child(ratio)
}

/// A link that does nothing in the templates.
fn link(id: &'static str, text: &'static str) -> Link {
    Link::new(id, text)
        .role(TextRole::Supporting)
        .on_click(move |_, _, cx| demo(format!("Demo: {text} would open here"), cx))
}

fn sign_up() -> Text {
    Text::new("Don't have an account? ")
        .role(TextRole::Supporting)
        .link(link("sign-up", "Sign up"))
}

fn terms() -> Text {
    Text::new("By clicking continue, you agree to our ")
        .role(TextRole::Supporting)
        .link(link("terms", "Terms of Service"))
        .text(" and ")
        .link(link("privacy", "Privacy Policy"))
        .text(".")
}

fn apple(label: &'static str) -> Button {
    Button::new("apple", label)
        .size(ElementSize::Lg)
        .icon(
            Icon::svg(icons::APPLE)
                .size(IconSize::Sm)
                .color(IconColor::Inherit),
        )
        .on_click(|_, _, cx| demo("Demo: Apple sign-in would start here", cx))
}

fn google(label: &'static str) -> Button {
    // An `Icon` has one color.
    static MARK: LazyLock<Arc<Image>> =
        LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Svg, icons::GOOGLE.to_vec())));
    Button::new("google", label)
        .size(ElementSize::Lg)
        .icon(img(MARK.clone()).size(px(16.0)))
        .on_click(|_, _, cx| demo("Demo: Google sign-in would start here", cx))
}

impl Render for LoginPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let page = cx.entity();
        div()
            .size_full()
            .bg(cx.tokens().color.background_body.hsla())
            .child(container_query(move |size, _, cx| {
                page.update(cx, |page, cx| {
                    let form = match page.look {
                        Look::Card => page.in_card(cx),
                        Look::Split => page.in_split(size.width, cx),
                    };
                    VStack::new().size_full().scrollable("page").child(
                        Center::new()
                            .padding(SpacingStep::S6)
                            .w_full()
                            .min_h_full()
                            .flex_none()
                            .child(form),
                    )
                })
            }))
    }
}
