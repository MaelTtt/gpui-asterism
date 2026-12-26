//! Chat, and the comment pin.

use std::rc::Rc;

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, BadgeVariant, ChatBubbleGroup, ChatComposer, ChatComposerDrawer, ChatComposerInput,
    ChatComposerInsert, ChatComposerStatus, ChatComposerStatusPosition, ChatComposerToken,
    ChatComposerTrigger, ChatDensity, ChatLayout, ChatLayoutScrollButton, ChatMessage,
    ChatMessageBubble, ChatMessageBubbleVariant, ChatMessageList, ChatMessageMetadata,
    ChatMessageSender, ChatMessageStatus, ChatSendButton, ChatSystemMessage,
    ChatSystemMessageVariant, ChatTokenizedText, ChatToolCall, ChatToolCallStatus, ChatToolCalls,
    CommentPin, CommentUser, CommentUserKind, ElementId, ElementSize, Elevation, EnterKeyHint,
    IntoElement, ParentElement as _, Styled as _, prelude::FluentBuilder as _, px,
};

use super::{
    Astryx, Children, ElementProp, parse,
    search::{SearchSourceProp, search_row, search_rows},
    values::{HeightStyle, NodeProp, NodesProp, Step, given},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct CommentPinProps {
    label: String,
    participants: Vec<CommentUserProp>,
    size: Option<Astryx<ElementSize>>,
    thread_count: Option<usize>,
    unread_count: Option<usize>,
    #[serde(default)]
    is_highlighted: bool,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    on_click: bool,
}

/// Astryx's `CommentUser` record.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CommentUserProp {
    id: String,
    name: String,
    #[serde(default)]
    kind: Astryx<CommentUserKind>,
    href: Option<String>,
    src: Option<String>,
}

pub(super) fn comment_pin(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CommentPinProps = parse(props)?;
    let participants = p.participants.into_iter().map(|user| {
        let mut record = CommentUser::new(user.id, user.name).kind(user.kind.0);
        if let Some(href) = user.href {
            record = record.href(href);
        }
        if let Some(src) = user.src {
            record = record.src(src);
        }
        record
    });
    Ok(CommentPin::new(id, p.label, participants)
        .when_some(p.size, |pin, size| pin.size(size.0))
        .when_some(p.thread_count, CommentPin::thread_count)
        .when_some(p.unread_count, CommentPin::unread_count)
        .highlighted(p.is_highlighted)
        .disabled(p.is_disabled)
        .when(p.on_click, |pin| pin.on_click(|_, _, _| {}))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ChatMessageProps {
    sender: Astryx<ChatMessageSender>,
    avatar: Option<ElementProp>,
    name: Option<String>,
    metadata: Option<ElementProp>,
    density: Option<Astryx<ChatDensity>>,
}

pub(super) fn chat_message(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatMessageProps = parse(props)?;
    let avatar = p.avatar.map(|e| e.build(&id, "avatar")).transpose()?;
    let metadata = p.metadata.map(|e| e.build(&id, "metadata")).transpose()?;
    let content = children.text_or_elements(&id)?;
    Ok(ChatMessage::new(id, p.sender.0)
        .when_some(avatar, ChatMessage::avatar)
        .when_some(p.name, ChatMessage::name)
        .when_some(metadata, ChatMessage::metadata)
        .when_some(p.density, |message, density| message.density(density.0))
        .children(content)
        .into_any_element())
}

/// A bubble's `width`: pixels, or a percentage.
#[derive(Deserialize)]
#[serde(untagged)]
enum BubbleWidthProp {
    Pixels(f32),
    Percent(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ChatMessageBubbleProps {
    #[serde(default)]
    variant: Astryx<ChatMessageBubbleVariant>,
    name: Option<NodeProp>,
    metadata: Option<NodeProp>,
    group: Option<Astryx<ChatBubbleGroup>>,
    width: Option<BubbleWidthProp>,
}

pub(super) fn chat_message_bubble(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatMessageBubbleProps = parse(props)?;
    let name = p.name.map(|n| n.build(&id, "name")).transpose()?;
    let metadata = p.metadata.map(|n| n.build(&id, "metadata")).transpose()?;
    let bubble = ChatMessageBubble::new()
        .variant(p.variant.0)
        .when_some(name, ChatMessageBubble::name)
        .when_some(metadata, ChatMessageBubble::metadata)
        .when_some(p.group, |bubble, group| bubble.group(group.0));
    let bubble = match p.width {
        None => bubble,
        Some(BubbleWidthProp::Pixels(width)) => bubble.width(px(width)),
        Some(BubbleWidthProp::Percent(width)) => {
            let percent = width
                .strip_suffix('%')
                .and_then(|n| n.parse::<f32>().ok())
                .ok_or_else(|| format!("width must be pixels or a percentage, got {width}"))?;
            bubble.width(gpui_asterism::relative(percent / 100.0))
        }
    };
    Ok(bubble
        .children(children.text_or_elements(&id)?)
        .into_any_element())
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ChatAlignProp {
    Top,
    #[default]
    Bottom,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ChatMessageListProps {
    #[serde(default)]
    density: Astryx<ChatDensity>,
    gap: Option<Step>,
    #[serde(default)]
    align: ChatAlignProp,
    #[serde(default)]
    is_streaming: bool,
    empty_state: Option<ElementProp>,
}

pub(super) fn chat_message_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatMessageListProps = parse(props)?;
    let empty = p.empty_state.map(|e| e.build(&id, "empty")).transpose()?;
    let messages = children.elements(&id)?;
    Ok(ChatMessageList::new(id)
        .density(p.density.0)
        .when_some(p.gap, |list, gap| list.gap(gap.0))
        .align_top(matches!(p.align, ChatAlignProp::Top))
        .streaming(p.is_streaming)
        .when_some(empty, ChatMessageList::empty_state)
        .children(messages)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ChatLayoutProps {
    composer: NodeProp,
    empty_state: Option<ElementProp>,
    /// `null` hides the layout's own button, which shows without the prop.
    #[serde(default, deserialize_with = "given")]
    scroll_button: Option<Option<ElementProp>>,
    #[serde(default)]
    density: Astryx<ChatDensity>,
    style: HeightStyle,
}

pub(super) fn chat_layout(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatLayoutProps = parse(props)?;
    let composer = p.composer.build(&id, "composer")?;
    let empty = p.empty_state.map(|e| e.build(&id, "empty")).transpose()?;
    let button = p
        .scroll_button
        .map(|button| button.map(|b| b.build(&id, "scroll-button")).transpose())
        .transpose()?;
    let messages = children.elements(&id)?;
    Ok(ChatLayout::new(id, composer)
        .density(p.density.0)
        .when_some(empty, ChatLayout::empty_state)
        .when_some(button, ChatLayout::scroll_button)
        .h(px(p.style.height))
        .children(messages)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ChatLayoutScrollButtonProps {
    is_visible: bool,
    label: Option<String>,
}

pub(super) fn chat_layout_scroll_button(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatLayoutScrollButtonProps = parse(props)?;
    Ok(ChatLayoutScrollButton::new(id)
        .visible(p.is_visible)
        .when_some(p.label, ChatLayoutScrollButton::label)
        .on_click(|_, _, _| {})
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ChatMessageMetadataProps {
    timestamp: Option<NodeProp>,
    footer: Option<NodeProp>,
    status: Option<Astryx<ChatMessageStatus>>,
}

pub(super) fn chat_message_metadata(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatMessageMetadataProps = parse(props)?;
    let timestamp = p.timestamp.map(|n| n.build(&id, "timestamp")).transpose()?;
    let footer = p.footer.map(|n| n.build(&id, "footer")).transpose()?;
    Ok(ChatMessageMetadata::new(id)
        .when_some(timestamp, ChatMessageMetadata::timestamp)
        .when_some(footer, ChatMessageMetadata::footer)
        .when_some(p.status, |metadata, status| metadata.status(status.0))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ChatSystemMessageProps {
    #[serde(default)]
    variant: Astryx<ChatSystemMessageVariant>,
    icon: Option<ElementProp>,
}

pub(super) fn chat_system_message(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatSystemMessageProps = parse(props)?;
    let icon = p.icon.map(|e| e.build(&id, "icon")).transpose()?;
    Ok(ChatSystemMessage::new(children.text()?)
        .variant(p.variant.0)
        .when_some(icon, ChatSystemMessage::icon)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ChatComposerProps {
    value: Option<String>,
    placeholder: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_stop_shown: bool,
    density: Option<Astryx<ChatDensity>>,
    elevation: Option<Astryx<Elevation>>,
    drawer: Option<NodeProp>,
    #[serde(default)]
    header_actions: NodesProp,
    #[serde(default)]
    header_context: NodesProp,
    input: Option<NodeProp>,
    #[serde(default)]
    footer_actions: NodesProp,
    #[serde(default)]
    send_actions: NodesProp,
    send_button: Option<NodeProp>,
    status: Option<ChatComposerStatusProp>,
    status_position: Option<Astryx<ChatComposerStatusPosition>>,
}

/// Astryx's `ChatComposerStatus`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChatComposerStatusProp {
    r#type: Astryx<ChatComposerStatus>,
    message: String,
}

pub(super) fn chat_composer(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatComposerProps = parse(props)?;
    let one = |node: Option<NodeProp>, name| node.map(|n| n.build(&id, name)).transpose();
    let drawer = one(p.drawer, "drawer")?;
    let input = one(p.input, "input-slot")?;
    let send_button = one(p.send_button, "send-slot")?;
    let header_actions = p.header_actions.build(&id, "header-action")?;
    let header_context = p.header_context.build(&id, "header-context")?;
    let footer_actions = p.footer_actions.build(&id, "footer-action")?;
    let send_actions = p.send_actions.build(&id, "send-action")?;
    let mut composer = ChatComposer::new(id)
        .disabled(p.is_disabled)
        .stop_shown(p.is_stop_shown)
        .when_some(p.value, ChatComposer::value)
        .when_some(p.placeholder, ChatComposer::placeholder)
        .when_some(p.density, |composer, density| composer.density(density.0))
        .when_some(p.elevation, |composer, elevation| {
            composer.elevation(elevation.0)
        })
        .when_some(drawer, ChatComposer::drawer)
        .when_some(input, ChatComposer::input)
        .when_some(send_button, ChatComposer::send_button)
        .when_some(p.status, |composer, status| {
            composer.status(status.r#type.0, status.message)
        })
        .when_some(p.status_position, |composer, position| {
            composer.status_position(position.0)
        });
    for action in header_actions {
        composer = composer.header_action(action);
    }
    for context in header_context {
        composer = composer.header_context(context);
    }
    for action in footer_actions {
        composer = composer.footer_action(action);
    }
    for action in send_actions {
        composer = composer.send_action(action);
    }
    Ok(composer.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ChatComposerDrawerProps {
    count: Option<usize>,
    label: Option<String>,
    collapsed_summary: Option<NodeProp>,
    is_collapsed: Option<bool>,
    #[serde(default)]
    default_is_collapsed: bool,
}

pub(super) fn chat_composer_drawer(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatComposerDrawerProps = parse(props)?;
    let summary = p
        .collapsed_summary
        .map(|n| n.build(&id, "summary"))
        .transpose()?;
    let items = children.elements(&id)?;
    Ok(ChatComposerDrawer::new(id)
        .default_collapsed(p.default_is_collapsed)
        .when_some(p.count, ChatComposerDrawer::count)
        .when_some(p.label, ChatComposerDrawer::label)
        .when_some(summary, ChatComposerDrawer::collapsed_summary)
        .when_some(p.is_collapsed, ChatComposerDrawer::collapsed)
        .children(items)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ChatSendButtonProps {
    #[serde(default)]
    is_stop_shown: bool,
    is_disabled: Option<bool>,
    send_icon: Option<NodeProp>,
    stop_icon: Option<NodeProp>,
    size: Option<Astryx<ElementSize>>,
}

pub(super) fn chat_send_button(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatSendButtonProps = parse(props)?;
    let send_icon = p.send_icon.map(|e| e.build(&id, "send")).transpose()?;
    let stop_icon = p.stop_icon.map(|e| e.build(&id, "stop")).transpose()?;
    Ok(ChatSendButton::new(id)
        .stop_shown(p.is_stop_shown)
        .when_some(p.is_disabled, ChatSendButton::disabled)
        .when_some(send_icon, ChatSendButton::send_icon)
        .when_some(stop_icon, ChatSendButton::stop_icon)
        .when_some(p.size, |button, size| button.size(size.0))
        .into_any_element())
}

/// Astryx's `ChatComposerToken` record, as a badge.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChatComposerTokenProp {
    value: String,
    label: String,
    #[serde(default)]
    variant: Astryx<BadgeVariant>,
    icon: Option<ElementProp>,
}

impl ChatComposerTokenProp {
    fn build(self, id: &ElementId) -> Result<ChatComposerToken, String> {
        let token = ChatComposerToken::new(self.value, self.label).variant(self.variant.0);
        let Some(icon) = self.icon else {
            return Ok(token);
        };
        // Checked here, as the token has nowhere to report an error later.
        icon.build(id, "icon")?;
        let id = id.clone();
        Ok(token.icon(move |_, _| {
            icon.build(&id, "icon")
                .unwrap_or_else(IntoElement::into_any_element)
        }))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ChatComposerInputProps {
    value: Option<String>,
    placeholder: Option<String>,
    max_rows: Option<usize>,
    #[serde(default)]
    triggers: Vec<ChatComposerTriggerProp>,
    label: Option<String>,
    is_disabled: Option<bool>,
    enter_key_hint: Option<Astryx<EnterKeyHint>>,
}

/// Astryx's `ChatComposerTrigger`. Choosing an item inserts the token of
/// `deserialize` whose value is the character and the item's id, or that
/// text.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ChatComposerTriggerProp {
    character: char,
    search_source: SearchSourceProp,
    render_item: Option<Map<String, Value>>,
    #[serde(default)]
    deserialize: Vec<ChatComposerTokenProp>,
    empty_search_text: Option<String>,
    loading_text: Option<String>,
    menu_label: Option<String>,
    #[serde(default)]
    has_multi_word_query: bool,
}

impl ChatComposerTriggerProp {
    fn build(self, id: &ElementId) -> Result<ChatComposerTrigger, String> {
        let tokens = self
            .deserialize
            .into_iter()
            .map(|token| token.build(id))
            .collect::<Result<Vec<_>, _>>()?;
        let token = Rc::new(move |value: &str| {
            let token = tokens.iter().find(|token| token.value().as_ref() == value);
            token.cloned()
        });
        let rows = self
            .render_item
            .map(|rows| search_rows(rows, id))
            .transpose()?;
        let (character, chosen, parent) = (self.character, token.clone(), id.clone());
        let source = self.search_source.build();
        let mut trigger = ChatComposerTrigger::new(character, source, move |item| {
            let value = format!("{character}{}", item.id());
            match chosen(&value) {
                Some(token) => ChatComposerInsert::from(token),
                None => format!("{value} ").into(),
            }
        })
        .deserialize(move |word| token(word))
        .multi_word_query(self.has_multi_word_query);
        if let Some(rows) = rows {
            trigger = trigger.render_item(move |item, _, _| search_row(&rows, item, &parent));
        }
        if let Some(text) = self.empty_search_text {
            trigger = trigger.empty_search_text(move |_, _| text.clone());
        }
        if let Some(text) = self.loading_text {
            trigger = trigger.loading_text(text);
        }
        if let Some(label) = self.menu_label {
            trigger = trigger.menu_label(label);
        }
        Ok(trigger)
    }
}

pub(super) fn chat_composer_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatComposerInputProps = parse(props)?;
    let triggers = p
        .triggers
        .into_iter()
        .map(|trigger| trigger.build(&id))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ChatComposerInput::new(id)
        .triggers(triggers)
        .when_some(p.value, ChatComposerInput::value)
        .when_some(p.placeholder, ChatComposerInput::placeholder)
        .when_some(p.max_rows, ChatComposerInput::max_rows)
        .when_some(p.label, ChatComposerInput::label)
        .when_some(p.is_disabled, ChatComposerInput::disabled)
        .when_some(p.enter_key_hint, |input, hint| input.enter_key_hint(hint.0))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ChatTokenizedTextProps {
    #[serde(default)]
    tokens: Vec<ChatComposerTokenProp>,
}

pub(super) fn chat_tokenized_text(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatTokenizedTextProps = parse(props)?;
    let tokens = p
        .tokens
        .into_iter()
        .map(|token| token.build(&id))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ChatTokenizedText::new(id, children.text()?)
        .tokens(tokens)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ChatToolCallProp {
    name: String,
    #[serde(default)]
    status: Astryx<ChatToolCallStatus>,
    target: Option<String>,
    duration: Option<String>,
    node: Option<String>,
    additions: Option<usize>,
    deletions: Option<usize>,
    stats: Option<String>,
    error_message: Option<String>,
    result_detail: Option<String>,
}

impl ChatToolCallProp {
    fn build(self) -> ChatToolCall {
        ChatToolCall::new(self.name)
            .status(self.status.0)
            .when_some(self.target, ChatToolCall::target)
            .when_some(self.duration, ChatToolCall::duration)
            .when_some(self.node, ChatToolCall::node)
            .when_some(self.additions, ChatToolCall::additions)
            .when_some(self.deletions, ChatToolCall::deletions)
            .when_some(self.stats, ChatToolCall::stats)
            .when_some(self.error_message, ChatToolCall::error_message)
            .when_some(self.result_detail, ChatToolCall::result_detail)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ChatToolCallsProps {
    calls: Vec<ChatToolCallProp>,
    label: Option<String>,
    is_expanded: Option<bool>,
    #[serde(default)]
    default_is_expanded: bool,
}

pub(super) fn chat_tool_calls(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ChatToolCallsProps = parse(props)?;
    let calls = p.calls.into_iter().map(ChatToolCallProp::build);
    Ok(ChatToolCalls::new(id, calls)
        .default_open(p.default_is_expanded)
        .when_some(p.label, ChatToolCalls::label)
        .when_some(p.is_expanded, ChatToolCalls::open)
        .into_any_element())
}
