//! What selectable text ([`super::Text::selectable`]) asks of the rest of the
//! window; `gpui-base` does the selecting.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    App, ClickEvent, ClipboardItem, ElementId, InteractiveElement, ParentElement, Styled, Window,
    prelude::FluentBuilder,
};
use gpui_kit::base::{TextSelection, input::Copy};

use super::{ContextMenu, ContextMenuItem, Kbd};
use crate::i18n::translate;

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

/// `area`, which shows selectable text, with the menu a right-click opens
/// while text is selected: Copy, as a browser's own menu. Where the app has a
/// [`ContextMenu`] of its own around it, that one opens instead.
pub(super) fn copy_menu<E>(id: ElementId, area: E, window: &mut Window, cx: &mut App) -> E
where
    E: InteractiveElement + ParentElement + Styled + FluentBuilder,
{
    // Kept from the press: one on the menu lets go of the selection.
    let copied = window
        .use_keyed_state((id.clone(), "copied"), cx, |_, _| {
            Rc::new(RefCell::new(String::new()))
        })
        .read(cx)
        .clone();
    let selected = copied.clone();
    ContextMenu::new((id, "copy-menu"))
        .open_when(move |window, cx| {
            let text = TextSelection::selected_text(window, cx).trim().to_owned();
            let is_selected = !text.is_empty();
            if is_selected {
                *selected.borrow_mut() = text;
            }
            is_selected
        })
        .items_on_open(move |_, cx| {
            vec![
                ContextMenuItem::new(translate(cx, "@asterism.textMenu.copy", &[]))
                    .end_content(Kbd::new("mod+c"))
                    .on_click(move |_, _, cx| {
                        let text = copied.borrow().clone();
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    })
                    .into(),
            ]
        })
        .on(area, window, cx)
}

/// Whether `event` ends a press that selected text, which is no click on the
/// surface around it (Astryx's `hasTextSelection`). A press lets go of the
/// selection before it, so one there at the click is the press's own.
pub(super) fn selected_text(event: &ClickEvent, window: &mut Window, cx: &mut App) -> bool {
    !event.is_keyboard() && TextSelection::has_selection(window, cx)
}
