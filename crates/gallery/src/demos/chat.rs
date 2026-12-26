//! Chat messages, the composer and comment pins.

use std::time::Duration;

use gpui_asterism::{prelude::FluentBuilder as _, *};

use crate::{COMPOSER_FILES, Gallery, row};

const CONVERSATION_ANSWER: &str =
    "This is an example, so every answer is the same. Scroll up before the next one comes.";

impl Gallery {
    pub(super) fn chat(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        let navi = |id: &'static str| Avatar::new(id).name("Navi");
        Card::new()
            .w(px(560.0))
            .max_w_full()
            .padding(SpacingStep::S0)
            .child(
                ChatMessageList::new("chat")
                    .child(
                        ChatSystemMessage::new("Today").variant(ChatSystemMessageVariant::Divider),
                    )
                    .child(
                        ChatMessage::new("chat-question", ChatMessageSender::User)
                            .child(
                                ChatMessageBubble::new()
                                    .group(ChatBubbleGroup::First)
                                    .child("The nightly build failed again."),
                            )
                            .child(
                                ChatMessageBubble::new()
                                    .group(ChatBubbleGroup::Last)
                                    .metadata(
                                        ChatMessageMetadata::new("chat-question-meta")
                                            .timestamp("2:30 PM")
                                            .status(ChatMessageStatus::Read),
                                    )
                                    .child("Can you find out why?"),
                            ),
                    )
                    .child(
                        ChatMessage::new("chat-answer", ChatMessageSender::Assistant)
                            .avatar(navi("chat-navi"))
                            .name("Navi")
                            .child(ChatToolCalls::new(
                                "chat-calls",
                                [
                                    ChatToolCall::new("read_log")
                                        .target("nightly.log")
                                        .duration("120ms")
                                        .result_detail(CodeBlock::new(
                                            "chat-log",
                                            "sync::retries_after_a_drop\n  timed out after 30s",
                                        )),
                                    ChatToolCall::new("run_tests")
                                        .target("cargo test sync")
                                        .node("navi")
                                        .status(ChatToolCallStatus::Error)
                                        .error_message("Exit code 101"),
                                    ChatToolCall::new("edit")
                                        .target("retry.rs")
                                        .additions(12)
                                        .deletions(3)
                                        .duration("1.2s"),
                                ],
                            ))
                            .child(
                                ChatMessageBubble::new()
                                    .metadata(
                                        ChatMessageMetadata::new("chat-answer-meta")
                                            .timestamp("2:31 PM")
                                            .footer("12 sources"),
                                    )
                                    .child(Markdown::new(
                                        "chat-answer-text",
                                        "One test timed out: `sync::retries_after_a_drop`. \
                                     It waits on **the real network**, so it fails when \
                                     the runner is slow.\n\n\
                                     1. Give it a fake clock\n\
                                     2. Raise the limit until then",
                                    )),
                            ),
                    )
                    .child(ChatSystemMessage::new("Grace joined the conversation"))
                    .child(
                        ChatMessage::new("chat-reply", ChatMessageSender::User).child(
                            ChatMessageBubble::new()
                                .metadata(
                                    ChatMessageMetadata::new("chat-reply-meta")
                                        .status(ChatMessageStatus::Sending),
                                )
                                .child(
                                    ChatTokenizedText::new(
                                        "chat-reply-text",
                                        "Let us do both. @grace can review.",
                                    )
                                    .tokens([ChatComposerToken::new("@grace", "Grace Hopper")
                                        .variant(BadgeVariant::Blue)]),
                                ),
                        ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn composer(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let people = [
            SearchableItem::new("ada", "Ada Lovelace"),
            SearchableItem::new("alan", "Alan Turing"),
            SearchableItem::new("grace", "Grace Hopper"),
        ];
        let commands = [
            SearchableItem::new("explain", "Explain a failure"),
            SearchableItem::new("review", "Review a change"),
            SearchableItem::new("test", "Run the tests"),
        ];
        VStack::new()
            .gap(SpacingStep::S3)
            .w(px(480.0))
            .max_w_full()
            .child(
                ChatComposer::new("composer")
                    .placeholder("Ask Navi, @ a person or / a command")
                    .stop_shown(self.composer_answering)
                    .when(!self.composer_files.is_empty(), |this| {
                        this.drawer(
                            ChatComposerDrawer::new("composer-files")
                                .count(self.composer_files.len())
                                .label("Files")
                                .children(self.composer_files.iter().map(|&file| {
                                    Token::new(file, file).on_remove(cx.listener(
                                        move |this, _, _, cx| {
                                            this.composer_files.retain(|f| *f != file);
                                            cx.notify();
                                        },
                                    ))
                                })),
                        )
                    })
                    .input(
                        ChatComposerInput::new("composer-input")
                            .trigger(ChatComposerTrigger::new('@', people, |person| {
                                ChatComposerToken::new(
                                    format!("@{}", person.id()),
                                    person.label().clone(),
                                )
                                .variant(BadgeVariant::Blue)
                            }))
                            .trigger(ChatComposerTrigger::new('/', commands, |command| {
                                format!("/{} ", command.id())
                            })),
                    )
                    .footer_action(
                        Button::new("composer-attach", "Attach")
                            .variant(ButtonVariant::Ghost)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.composer_files = COMPOSER_FILES.to_vec();
                                cx.notify();
                            })),
                    )
                    .on_submit(cx.listener(|this, message: &SharedString, _, cx| {
                        this.composer_sent = message.clone();
                        this.composer_answering = true;
                        cx.notify();
                    }))
                    .on_stop(cx.listener(|this, (), _, cx| {
                        this.composer_answering = false;
                        cx.notify();
                    })),
            )
            .when(!self.composer_sent.is_empty(), |this| {
                this.child(
                    Text::new(format!("Sent: {}", self.composer_sent)).role(TextRole::Supporting),
                )
            })
            .child(
                ChatComposer::new("composer-offline")
                    .density(ChatDensity::Compact)
                    .elevation(Elevation::None)
                    .placeholder("Reply to Grace")
                    .status(
                        ChatComposerStatus::Warning,
                        "You are offline. Messages go out once you are back.",
                    ),
            )
            .into_any_element()
    }

    pub(super) fn chat_layout(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        Card::new()
            .w(px(480.0))
            .max_w_full()
            .h(px(420.0))
            .padding(SpacingStep::S0)
            .child(
                ChatLayout::new(
                    "chat-layout",
                    ChatComposer::new("chat-layout-composer")
                        .placeholder("Ask Navi")
                        .stop_shown(self.conversation_answer.is_some())
                        .on_submit(cx.listener(|this, message: &SharedString, _, cx| {
                            this.conversation
                                .push((ChatMessageSender::User, message.clone()));
                            this.conversation_answer = Some(cx.spawn(async |this, cx| {
                                cx.background_executor()
                                    .timer(Duration::from_millis(1500))
                                    .await;
                                let _ = this.update(cx, |this, cx| {
                                    this.conversation.push((
                                        ChatMessageSender::Assistant,
                                        CONVERSATION_ANSWER.into(),
                                    ));
                                    this.conversation_answer = None;
                                    cx.notify();
                                });
                            }));
                            cx.notify();
                        }))
                        .on_stop(cx.listener(|this, (), _, cx| {
                            this.conversation_answer = None;
                            cx.notify();
                        })),
                )
                .child(
                    ChatMessageList::new("chat-layout-messages").children(
                        self.conversation
                            .iter()
                            .enumerate()
                            .map(|(ix, (sender, text))| {
                                ChatMessage::new(("chat-layout-message", ix), *sender)
                                    .child(ChatMessageBubble::new().child(text.clone()))
                            }),
                    ),
                ),
            )
            .into_any_element()
    }

    pub(super) fn comment_pins(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let ada = CommentUser::new("ada", "Ada Lovelace");
        let grace = CommentUser::new("grace", "Grace Hopper");
        let alan = CommentUser::new("alan", "Alan Turing");
        let lin = CommentUser::new("lin", "Lin Chen");
        row()
            .child(
                CommentPin::new("pin-ada", "Open comment from Ada", [ada.clone()])
                    .highlighted(self.pin_open)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.pin_open = !this.pin_open;
                        cx.notify();
                    })),
            )
            .child(
                CommentPin::new(
                    "pin-grace",
                    "Open comment from Grace, unread",
                    [grace.clone()],
                )
                .size(ElementSize::Md)
                .unread_count(1),
            )
            .child(
                CommentPin::new(
                    "pin-group",
                    "Open 3 comments from Ada and Grace",
                    [ada.clone(), grace.clone()],
                )
                .thread_count(3),
            )
            .child(
                CommentPin::new(
                    "pin-crowd",
                    "Open 12 comments, 2 unread",
                    [ada.clone(), grace, alan, lin],
                )
                .size(ElementSize::Lg)
                .thread_count(12)
                .unread_count(2),
            )
            .child(
                CommentPin::new("pin-resolved", "Resolved comment from Ada", [ada]).disabled(true),
            )
            .into_any_element()
    }
}
