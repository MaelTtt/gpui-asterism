//! Astryx's `ai-chat` page template: a conversation with an agent beside the
//! document it wrote. The texts are the template's own
//! (`packages/cli/assets/templates/pages/ai-chat` in Astryx's repository).

use std::time::{Duration, SystemTime};

use gpui_asterism::{prelude::FluentBuilder as _, *};

use super::icons;

/// Where the document stops fitting beside the conversation
/// (`MOBILE_MAX_WIDTH` in the template).
const NARROW: Pixels = px(767.0);

const TITLE: &str = "JWT Token Refresh: Design & Rollout";
const SUBTITLE: &str = "Document · Updated just now";
const DOCUMENT: &str = include_str!("ai_chat/document.md");
const FIX: &str = include_str!("ai_chat/middleware.ts");
const TEST: &str = include_str!("ai_chat/middleware.test.ts");

const FOUND: &str = "Found the issue. In `middleware.ts`, the token validation runs **before** \
the refresh check. When a token expires, the middleware rejects the request immediately instead \
of attempting a refresh.

Here's the problematic sequence:

1. Request arrives with an expired access token
2. `validateToken()` throws `TokenExpiredError`
3. The catch block returns `401` — never reaching `refreshToken()`

The fix is to catch `TokenExpiredError` specifically and attempt a refresh before rejecting:";

const TESTED: &str = "Added a test for the refresh flow. All **4 tests** pass:

| Test | Status |
|------|--------|
| Valid token passes through | ✅ |
| Expired token triggers refresh | ✅ |
| Expired token with invalid refresh returns 401 | ✅ |
| Malformed token returns 401 immediately | ✅ |";

const DRAFTED: &str = "I've drafted a design doc covering the problem, the fix, and the test \
matrix — pulling straight from the changes we just made.

Open the document below to review it. Want me to expand any section?";

const ADDING: &str = "On it — adding a **Rollout & Monitoring** section with a staged flag ramp \
and the alert thresholds. Updating the document now.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum ComposerMode {
    Ask,
    Edit,
}

pub(crate) struct AiChat {
    mode: ComposerMode,
    /// The document beside the conversation.
    panel_open: bool,
    panel: ResizableState,
    /// The document over the whole window, where there is no room beside.
    dialog_open: bool,
    /// How wide the page was last painted.
    width: Pixels,
}

impl AiChat {
    pub(crate) fn new() -> Self {
        Self {
            mode: ComposerMode::Ask,
            panel_open: true,
            panel: ResizableState::new(640.0),
            dialog_open: false,
            width: px(1280.0),
        }
    }

    fn is_narrow(&self) -> bool {
        self.width <= NARROW
    }

    fn open_document(&mut self, cx: &mut Context<'_, Self>) {
        if self.is_narrow() {
            self.dialog_open = true;
        } else {
            self.panel_open = true;
        }
        cx.notify();
    }

    fn composer(&self, cx: &mut Context<'_, Self>) -> ChatComposer {
        let (label, placeholder) = match self.mode {
            ComposerMode::Ask => ("Ask", "Ask anything..."),
            ComposerMode::Edit => ("Edit", "Describe your edit..."),
        };
        let choose = |mode: ComposerMode| {
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.mode = mode;
                cx.notify();
            })
        };
        ChatComposer::new("ai-chat-composer")
            .placeholder(placeholder)
            .on_submit(|_, _, cx| demo("Demo: your message would send here", cx))
            .header_action(
                tool("ai-chat-mention", "Mention", icons::MENTION).on_click(|_, _, cx| {
                    demo("Demo: a list of people to mention would open here", cx)
                }),
            )
            .header_action(
                tool("ai-chat-attach", "Attach", icons::ATTACH)
                    .on_click(|_, _, cx| demo("Demo: a file picker would open here", cx)),
            )
            .footer_action(
                DropdownMenu::new("ai-chat-mode")
                    .button(
                        Button::new("ai-chat-mode-button", label)
                            .variant(ButtonVariant::Ghost)
                            .size(ElementSize::Sm),
                    )
                    .child(DropdownMenuItem::new("Ask").on_click(choose(ComposerMode::Ask)))
                    .child(DropdownMenuItem::new("Edit").on_click(choose(ComposerMode::Edit))),
            )
    }

    fn conversation(cx: &mut Context<'_, Self>) -> ChatMessageList {
        ChatMessageList::new("ai-chat-messages")
            .child(ChatSystemMessage::new("Today").variant(ChatSystemMessageVariant::Divider))
            .child(
                ChatMessage::new("ai-chat-review", ChatMessageSender::User)
                    .child(
                        HStack::new()
                            .gap(SpacingStep::S1)
                            .wrap(StackWrap::Wrap)
                            .child(Token::new("ai-chat-file-1", "auth-service.ts"))
                            .child(Token::new("ai-chat-file-2", "middleware.ts")),
                    )
                    .child(
                        ChatMessageBubble::new()
                            .metadata(
                                ChatMessageMetadata::new("ai-chat-review-meta")
                                    .timestamp(time("ai-chat-review-time", 0)),
                            )
                            .child(
                                ChatTokenizedText::new(
                                    "ai-chat-review-text",
                                    "@agent Can you review these auth files? The JWT refresh \
                                     logic seems broken — tokens expire but the middleware \
                                     doesn't catch it.",
                                )
                                .tokens([ChatComposerToken::new("@agent", "@Agent")
                                    .variant(BadgeVariant::Blue)]),
                            ),
                    ),
            )
            .child(
                agent("ai-chat-found")
                    .child(ghost().child(
                        "Looking into the auth files now. Let me read through the code and \
                         trace the token refresh flow.",
                    ))
                    .child(
                        ChatToolCalls::new(
                            "ai-chat-reading",
                            [
                                ChatToolCall::new("read")
                                    .target("auth-service.ts")
                                    .duration("45ms"),
                                ChatToolCall::new("read")
                                    .target("middleware.ts")
                                    .duration("38ms"),
                                ChatToolCall::new("bash")
                                    .target("grep -rn \"refreshToken\" src/")
                                    .duration("120ms")
                                    .node("cli:remote-server"),
                            ],
                        )
                        .default_open(true),
                    )
                    .child(ghost().child(prose("ai-chat-found-text", FOUND)))
                    .child(
                        ghost().child(
                            CodeBlock::new("ai-chat-fix", FIX.trim_end())
                                .title("middleware.ts")
                                .language("typescript"),
                        ),
                    )
                    .child(ChatToolCalls::new(
                        "ai-chat-editing",
                        [ChatToolCall::new("edit")
                            .target("middleware.ts")
                            .duration("85ms")
                            .additions(8)
                            .deletions(2)],
                    ))
                    .child(
                        ChatMessageMetadata::new("ai-chat-found-meta")
                            .timestamp(time("ai-chat-found-time", 30))
                            .footer(
                                Text::new("Agent")
                                    .role(TextRole::Supporting)
                                    .color(TextColor::Secondary),
                            ),
                    ),
            )
            .child(
                ChatMessage::new("ai-chat-ask-test", ChatMessageSender::User)
                    .child(
                        ChatMessageBubble::new()
                            .group(ChatBubbleGroup::First)
                            .child("Nice catch, that makes sense"),
                    )
                    .child(
                        ChatMessageBubble::new()
                            .group(ChatBubbleGroup::Last)
                            .metadata(
                                ChatMessageMetadata::new("ai-chat-ask-test-meta")
                                    .timestamp(time("ai-chat-ask-test-time", 60))
                                    .status(ChatMessageStatus::Delivered),
                            )
                            .child("Can you also add a test for the refresh path?"),
                    ),
            )
            .child(
                agent("ai-chat-tested")
                    .child(
                        ChatToolCalls::new(
                            "ai-chat-testing",
                            [
                                ChatToolCall::new("read")
                                    .target("middleware.test.ts")
                                    .duration("32ms"),
                                ChatToolCall::new("edit")
                                    .target("middleware.test.ts")
                                    .duration("110ms")
                                    .additions(24)
                                    .deletions(0),
                                ChatToolCall::new("bash")
                                    .target("yarn test middleware")
                                    .duration("3.2s")
                                    .node("cli:remote-server"),
                            ],
                        )
                        .default_open(true),
                    )
                    .child(ghost().child(prose("ai-chat-tested-text", TESTED)))
                    .child(
                        ghost().child(
                            CodeBlock::new("ai-chat-test", TEST.trim_end())
                                .title("middleware.test.ts")
                                .language("typescript"),
                        ),
                    )
                    .child(
                        ChatMessageMetadata::new("ai-chat-tested-meta")
                            .timestamp(time("ai-chat-tested-time", 105)),
                    ),
            )
            .child(ChatSystemMessage::new("Changes saved to workspace"))
            .child(
                ChatMessage::new("ai-chat-ask-doc", ChatMessageSender::User).child(
                    ChatMessageBubble::new()
                        .metadata(
                            ChatMessageMetadata::new("ai-chat-ask-doc-meta")
                                .timestamp(time("ai-chat-ask-doc-time", 180)),
                        )
                        .child(
                            "Looks solid. Before I open the PR, can you write up a short design \
                             doc explaining the token-refresh flow for the team?",
                        ),
                ),
            )
            .child(
                agent("ai-chat-drafted")
                    .child(ghost().child(prose("ai-chat-drafted-text", DRAFTED)))
                    .child(
                        ghost()
                            .width(relative(1.0))
                            .metadata(
                                ChatMessageMetadata::new("ai-chat-drafted-meta")
                                    .timestamp(time("ai-chat-drafted-time", 220)),
                            )
                            .child(Self::document_card(cx)),
                    ),
            )
            .child(
                ChatMessage::new("ai-chat-ask-more", ChatMessageSender::User).child(
                    ChatMessageBubble::new()
                        .metadata(
                            ChatMessageMetadata::new("ai-chat-ask-more-meta")
                                .timestamp(time("ai-chat-ask-more-time", 300))
                                .status(ChatMessageStatus::Delivered),
                        )
                        .child(
                            "This is great. Can you add a section on rollout and monitoring at \
                             the end?",
                        ),
                ),
            )
            .child(
                agent("ai-chat-adding")
                    .child(ghost().child(prose("ai-chat-adding-text", ADDING)))
                    .child(ChatToolCalls::new(
                        "ai-chat-running",
                        [ChatToolCall::new("edit")
                            .target("docs/token-refresh.md")
                            .status(ChatToolCallStatus::Running)
                            .node("cli:remote-server")],
                    ))
                    .child(
                        ChatMessageMetadata::new("ai-chat-adding-meta")
                            .timestamp(time("ai-chat-adding-time", 330)),
                    ),
            )
    }

    /// The card in the conversation that opens the document.
    fn document_card(cx: &mut Context<'_, Self>) -> ClickableCard {
        ClickableCard::new("ai-chat-open", format!("Open {TITLE}"))
            .variant(CardVariant::Muted)
            .padding(cx.tokens().space.s3)
            .w_full()
            .max_w(px(360.0))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_document(cx)))
            .child(
                HStack::new()
                    .gap(SpacingStep::S3)
                    .v_align(StackAlign::Center)
                    .child(Icon::svg(icons::DOCUMENT).color(IconColor::Secondary))
                    .child(
                        StackItem::new()
                            .size(StackItemSize::Fill)
                            .child(title_and("Document")),
                    )
                    .child(
                        Icon::new(IconName::ChevronRight)
                            .size(IconSize::Sm)
                            .color(IconColor::Secondary),
                    ),
            )
    }

    fn document_panel(&self, panel: &Resizable, cx: &mut Context<'_, Self>) -> Card {
        Card::new()
            .variant(CardVariant::Transparent)
            .padding(0.0)
            .flex()
            .flex_col()
            .flex_none()
            .w(px(panel.size()))
            .h_full()
            .overflow_hidden()
            .child(
                Toolbar::new("ai-chat-toolbar", "Artifact actions")
                    .dividers([SectionDivider::Bottom])
                    .start(
                        HStack::new()
                            .gap(SpacingStep::S3)
                            .v_align(StackAlign::Center)
                            .child(
                                Icon::svg(icons::DOCUMENT)
                                    .size(IconSize::Sm)
                                    .color(IconColor::Secondary),
                            )
                            .child(title_and(SUBTITLE)),
                    )
                    .end(
                        DropdownMenu::new("ai-chat-version")
                            .button(
                                Button::new("ai-chat-version-button", "v2")
                                    .variant(ButtonVariant::Ghost)
                                    .size(ElementSize::Sm),
                            )
                            .children(versions()),
                    )
                    .end(
                        tool("ai-chat-copy", "Copy", icons::CLIPBOARD)
                            .on_click(|_, _, cx| copy_document(cx)),
                    )
                    .end(
                        tool("ai-chat-share", "Share", icons::SHARE)
                            .on_click(|_, _, cx| demo("Demo: sharing would start here", cx)),
                    )
                    .end(
                        tool_with(
                            "ai-chat-close",
                            "Close document",
                            Icon::new(IconName::Close),
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| {
                                this.panel_open = false;
                                cx.notify();
                            },
                        )),
                    ),
            )
            .child(document("ai-chat-panel-document"))
    }

    fn document_dialog(&self, cx: &mut Context<'_, Self>) -> Dialog {
        let set_open =
            |this: &mut Self, open: &bool, _: &mut Window, cx: &mut Context<'_, Self>| {
                this.dialog_open = *open;
                cx.notify();
            };
        let actions = MoreMenu::new("ai-chat-dialog-actions")
            .label("Document actions")
            .size(ElementSize::Sm)
            .child(
                DropdownMenuGroup::new()
                    .title("Version")
                    .children(versions()),
            )
            .child(DropdownMenuDivider::new())
            .child(
                DropdownMenuItem::new("Copy")
                    .icon(Icon::svg(icons::CLIPBOARD).size(IconSize::Sm))
                    .on_click(|_, _, cx| copy_document(cx)),
            )
            .child(
                DropdownMenuItem::new("Share")
                    .icon(Icon::svg(icons::SHARE).size(IconSize::Sm))
                    .on_click(|_, _, cx| demo("Demo: sharing would start here", cx)),
            );
        Dialog::new("ai-chat-dialog")
            .variant(DialogVariant::Fullscreen)
            .purpose(DialogPurpose::Info)
            .open(self.dialog_open)
            .on_open_change(cx.listener(set_open))
            .child(
                Layout::new()
                    .header(
                        DialogHeader::new("ai-chat-dialog-header", TITLE)
                            .subtitle(SUBTITLE)
                            .has_divider(true)
                            .on_open_change(cx.listener(set_open))
                            .end_content(actions),
                    )
                    .content(
                        LayoutContent::new()
                            .padding(0.0)
                            .scrollable(false)
                            .child(document("ai-chat-dialog-document")),
                    ),
            )
    }
}

impl Render for AiChat {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let t = cx.tokens();
        let beside = self.panel_open && !self.is_narrow();
        let panel = Resizable::new("ai-chat-panel", self.panel)
            .min_size(480.0)
            .max_size(960.0)
            .on_change(cx.listener(|this, next: &ResizableState, _, cx| {
                this.panel = *next;
                cx.notify();
            }));
        let page = cx.entity();
        div()
            .relative()
            .flex()
            .size_full()
            .bg(t.color.background_surface.hsla())
            .child(
                canvas(
                    move |bounds, _, cx| {
                        page.update(cx, |this, cx| {
                            if this.width != bounds.size.width {
                                this.width = bounds.size.width;
                                cx.notify();
                            }
                        });
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .when(beside, |this| this.pr(px(t.space.s2)))
                    .child(
                        ChatLayout::new("ai-chat", self.composer(cx))
                            .density(ChatDensity::Spacious)
                            .flex_1()
                            .min_h_0()
                            .child(Self::conversation(cx)),
                    ),
            )
            .when(beside, |this| {
                this.child(
                    ResizeHandle::new(&panel)
                        .reversed(true)
                        .pill_placement(PillPlacement::Start)
                        .has_divider(true)
                        .label("Resize artifact panel"),
                )
                .child(self.document_panel(&panel, cx))
            })
            .child(self.document_dialog(cx))
    }
}

/// What the template says in a toast where an app would act.
fn demo(message: &'static str, cx: &mut App) {
    show_toast(ToastOptions::new(message).unique_id(message), cx);
}

fn copy_document(cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(DOCUMENT.to_owned()));
    show_toast(ToastOptions::new("Copied").unique_id("copy"), cx);
}

fn tool(id: &'static str, label: &'static str, icon: &'static [u8]) -> IconButton {
    tool_with(id, label, Icon::svg(icon))
}

fn tool_with(id: &'static str, label: &'static str, icon: Icon) -> IconButton {
    IconButton::new(id, label, icon.size(IconSize::Sm))
        .variant(ButtonVariant::Ghost)
        .size(ElementSize::Sm)
}

fn versions() -> [DropdownMenuItem; 2] {
    [
        DropdownMenuItem::new("v2 (current)")
            .on_click(|_, _, cx| demo("Demo: version 2 is already shown", cx)),
        DropdownMenuItem::new("v1")
            .on_click(|_, _, cx| demo("Demo: version 1 would open here", cx)),
    ]
}

/// The document's title over a line about it.
fn title_and(line: &'static str) -> Stack {
    VStack::new()
        .gap(SpacingStep::S0)
        .child(
            Text::new(TITLE)
                .role(TextRole::Label)
                .weight(TextWeight::Semibold),
        )
        .child(
            Text::new(line)
                .role(TextRole::Supporting)
                .color(TextColor::Secondary),
        )
}

fn document(id: &'static str) -> impl IntoElement {
    let text = Markdown::new((ElementId::from(id), "text"), DOCUMENT);
    div().flex_1().h_full().min_h_0().child(
        ScrollableArea::new(id, "Document")
            .height(relative(1.0))
            .child(
                Section::new().variant(SectionVariant::Transparent).child(
                    VStack::new()
                        .gap(SpacingStep::S2)
                        .w_full()
                        .max_w(px(720.0))
                        .mx_auto()
                        .child(Heading::new(1, TITLE))
                        .child(text),
                ),
            ),
    )
}

fn agent(id: &'static str) -> ChatMessage {
    ChatMessage::new(id, ChatMessageSender::Assistant)
        .avatar(Avatar::new((ElementId::from(id), "avatar")).name("Agent"))
}

fn ghost() -> ChatMessageBubble {
    ChatMessageBubble::new().variant(ChatMessageBubbleVariant::Ghost)
}

fn prose(id: &'static str, text: &'static str) -> Markdown {
    Markdown::new(id, text).density(MarkdownDensity::Compact)
}

/// The time `seconds` after the conversation began, April 29, 2026 at 10:15.
fn time(id: &'static str, seconds: u64) -> Timestamp {
    let began = SystemTime::UNIX_EPOCH + Duration::from_secs(1_777_457_700);
    Timestamp::new(id, began + Duration::from_secs(seconds))
        .format(TimestampFormat::Time)
        .time_zone("UTC")
}
