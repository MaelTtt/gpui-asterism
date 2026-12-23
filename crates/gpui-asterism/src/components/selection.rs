//! What selectable text ([`super::Text::selectable`]) asks of the rest of the
//! window; `gpui-base` does the selecting.

use gpui::{App, ClickEvent, ClipboardItem, Window};
use gpui_kit::base::{TextSelection, input::Copy};

/// Copies the selected text while nothing is focused, as after a drag over
/// it. GPUI then dispatches keys above the key context `Root` binds its own
/// copy in.
pub(super) fn init(cx: &mut App) {
    cx.observe_keystrokes(|event, window, cx| {
        if event.action.is_some() || window.focused(cx).is_some() {
            return;
        }
        let copies = cx
            .key_bindings()
            .borrow()
            .bindings_for_action(&Copy)
            .any(|binding| {
                binding.match_keystrokes(std::slice::from_ref(&event.keystroke)) == Some(false)
            });
        if !copies {
            return;
        }
        // Trimmed, as `Root` copies it.
        let text = TextSelection::selected_text(window, cx).trim().to_owned();
        if !text.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    })
    .detach();
}

/// Whether `event` ends a press that selected text, which is no click on the
/// surface around it (Astryx's `hasTextSelection`). A press lets go of the
/// selection before it, so one there at the click is the press's own.
pub(super) fn selected_text(event: &ClickEvent, window: &mut Window, cx: &mut App) -> bool {
    !event.is_keyboard() && TextSelection::has_selection(window, cx)
}
