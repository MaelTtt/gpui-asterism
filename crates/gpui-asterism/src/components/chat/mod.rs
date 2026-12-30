//! Astryx's Chat: the messages of a conversation and the list they sit in.

mod anchor;
mod bubble;
mod composer;
mod composer_draft;
mod composer_drawer;
mod composer_input;
mod composer_trigger;
mod follow;
mod layout;
mod message;
mod message_list;
mod metadata;
mod pasted_text;
mod send_button;
mod system_message;
mod tokenized_text;
mod tool_calls;
mod virtual_messages;

use std::{cell::Cell, rc::Rc};

use asterism_tokens::Tokens;

pub use bubble::{ChatBubbleGroup, ChatMessageBubble, ChatMessageBubbleVariant};
pub use composer::{ChatComposer, ChatComposerStatus, ChatComposerStatusPosition};
pub use composer_drawer::ChatComposerDrawer;
pub use composer_input::{ChatComposerFile, ChatComposerInput, ChatComposerInputHandle};
pub use composer_trigger::{ChatComposerInsert, ChatComposerTrigger};
pub use follow::ChatScrollHandle;
pub use layout::{ChatLayout, ChatLayoutScrollButton};
pub use message::ChatMessage;
pub use message_list::ChatMessageList;
pub use metadata::{ChatMessageMetadata, ChatMessageStatus};
pub use pasted_text::ChatPastedTextToken;
pub use send_button::ChatSendButton;
pub use system_message::{ChatSystemMessage, ChatSystemMessageVariant};
pub use tokenized_text::{ChatComposerToken, ChatTokenizedText};
pub use tool_calls::{ChatToolCall, ChatToolCallStatus, ChatToolCalls};

use super::astryx_values;

/// Who sent a [`ChatMessage`]: the user's messages sit at the end of the
/// line, an assistant's at its start and the system's in the middle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChatMessageSender {
    User,
    #[default]
    Assistant,
    System,
}

astryx_values!(ChatMessageSender {
    User => "user",
    Assistant => "assistant",
    System => "system",
});

/// How tightly a [`ChatMessageList`] and its messages are spaced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChatDensity {
    Compact,
    #[default]
    Balanced,
    Spacious,
}

astryx_values!(ChatDensity {
    Compact => "compact",
    Balanced => "balanced",
    Spacious => "spacious",
});

impl ChatDensity {
    /// The gap between the parts of one message.
    fn part_gap(self, t: &Tokens) -> f32 {
        match self {
            Self::Compact => t.space.s0_5,
            Self::Balanced => t.space.s1,
            Self::Spacious => t.space.s1_5,
        }
    }
}

/// What a [`ChatMessageList`] tells its messages (Astryx's
/// `ChatListContext`).
#[derive(Clone, Copy)]
struct ListContext {
    density: ChatDensity,
}

/// What a [`ChatMessage`] tells its bubbles and metadata (Astryx's
/// `ChatMessageContext`).
#[derive(Clone)]
struct MessageContext {
    sender: ChatMessageSender,
    density: ChatDensity,
    /// Set by a bubble that shows a name, which moves the message's avatar
    /// down to it (Astryx's `:has([data-chat-name])`).
    named: Rc<Cell<bool>>,
}
