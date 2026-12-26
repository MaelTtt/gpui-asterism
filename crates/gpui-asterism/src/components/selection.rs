//! What selectable text ([`super::Text::selectable`]) asks of the rest of the
//! window; `gpui-base` does the selecting.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    App, ClickEvent, ClipboardItem, ElementId, InteractiveElement, ParentElement, SharedString,
    Styled, Window, prelude::FluentBuilder,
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
    menu(id, area, None, window, cx)
}

/// `area`, a link to `address`, with the menu a right-click, Shift-F10 or the
/// Menu key opens on it: Copy link, and Copy while text is selected. It gives
/// way to a menu of the app's as [`copy_menu`]'s does.
pub(super) fn link_menu<E>(
    id: ElementId,
    area: E,
    address: SharedString,
    window: &mut Window,
    cx: &mut App,
) -> E
where
    E: InteractiveElement + ParentElement + Styled + FluentBuilder,
{
    menu(id, area, Some(address), window, cx)
}

fn menu<E>(
    id: ElementId,
    area: E,
    address: Option<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> E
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
    let is_link = address.is_some();
    ContextMenu::new((id, "copy-menu"))
        .open_when(move |window, cx| {
            let text = TextSelection::selected_text(window, cx).trim().to_owned();
            let opens = is_link || !text.is_empty();
            if opens {
                *selected.borrow_mut() = text;
            }
            opens
        })
        .opens_from_keys(is_link)
        .items_on_open(move |_, cx| {
            let mut rows = Vec::new();
            if let Some(address) = address {
                rows.push(
                    ContextMenuItem::new(translate(cx, "@asterism.textMenu.copyLink", &[]))
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(address.to_string()));
                        })
                        .into(),
                );
            }
            if !copied.borrow().is_empty() {
                rows.push(
                    ContextMenuItem::new(translate(cx, "@asterism.textMenu.copy", &[]))
                        .end_content(Kbd::new("mod+c"))
                        .on_click(move |_, _, cx| {
                            let text = copied.borrow().clone();
                            cx.write_to_clipboard(ClipboardItem::new_string(text));
                        })
                        .into(),
                );
            }
            rows
        })
        .on(area, window, cx)
}

/// Whether `event` ends a press that selected text, which is no click on the
/// surface around it (Astryx's `hasTextSelection`). A press lets go of the
/// selection before it, so one there at the click is the press's own.
pub(super) fn selected_text(event: &ClickEvent, window: &mut Window, cx: &mut App) -> bool {
    !event.is_keyboard() && TextSelection::has_selection(window, cx)
}
