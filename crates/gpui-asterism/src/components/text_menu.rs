//! The menu a right-click on a field's text opens: Cut, Copy, Paste and
//! Select all. Astryx leaves it to the browser, whose own menu takes no
//! focus from the field; here the field keeps what it shows and reports no
//! blur while the menu holds focus for it.

use std::{cell::Cell, rc::Rc};

use gpui::{
    Action, App, Entity, FocusHandle, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, ParentElement as _, SharedString, Styled as _, Window,
    base::input::{Copy, Cut, InputEvent, Paste, SelectAll},
    prelude::FluentBuilder as _,
};

use crate::{
    i18n::translate,
    mirror::{Div, div},
};

use super::{
    ContextMenu, ContextMenuDivider, ContextMenuItem, DropdownMenuEntry, Kbd,
    focus_within::focus_within, text_field::Engine,
};

pub(super) struct TextMenu<E: Engine> {
    editor: Entity<E>,
    /// Contains the focus of the text and of its menu.
    within: FocusHandle,
    /// Whether the menu has the field's focus.
    held: Rc<Cell<bool>>,
}

impl<E: Engine> Clone for TextMenu<E> {
    fn clone(&self) -> Self {
        Self {
            editor: self.editor.clone(),
            within: self.within.clone(),
            held: self.held.clone(),
        }
    }
}

impl<E: Engine> TextMenu<E> {
    pub(super) fn new(editor: &Entity<E>, cx: &mut App) -> Self {
        let within = cx.focus_handle().tab_stop(false);
        editor.update(cx, |editor, cx| editor.mark_selection_for(&within, cx));
        Self {
            editor: editor.clone(),
            within,
            held: Rc::default(),
        }
    }

    pub(super) fn within(&self) -> &FocusHandle {
        &self.within
    }

    /// Whether `event` is only the menu taking the field's focus or giving
    /// it back, which the field does not report.
    pub(super) fn holds(&self, event: &InputEvent, window: &Window, cx: &App) -> bool {
        match event {
            InputEvent::Blur if self.within.contains_focused(window, cx) => {
                self.held.set(true);
                true
            }
            InputEvent::Focus => self.held.take(),
            _ => false,
        }
    }

    /// Whether focus has left the field from its menu, so that its blur is
    /// still to be reported.
    pub(super) fn let_go(&self) -> bool {
        self.held.take()
    }

    /// `input`, the element that draws the editor, with its menu.
    pub(super) fn around(&self, input: impl IntoElement, disabled: bool) -> Div {
        let editor = self.editor.clone();
        let menu = ContextMenu::new(("text-menu", self.editor.entity_id()))
            .disabled(disabled)
            .items_on_open(move |_, cx| entries(&editor, cx))
            .w_full()
            .child(input);
        let focus = self.editor.clone();
        div()
            .w_full()
            .min_w_0()
            // As in a browser, the press gives the field focus, which comes
            // back to it as the menu closes.
            .when(!disabled, |this| {
                this.capture_any_mouse_down(move |event: &MouseDownEvent, window, cx| {
                    let focus = focus.read(cx).focus_handle(cx);
                    if event.button == MouseButton::Right && !focus.is_focused(window) {
                        window.focus(&focus, cx);
                    }
                })
            })
            .child(focus_within(&self.within, menu))
    }
}

fn entries<E: Engine>(editor: &Entity<E>, cx: &mut App) -> Vec<DropdownMenuEntry> {
    let state = editor.read(cx);
    let can = state.capabilities();
    let empty = state.text().is_empty();
    let item = |key: &str, keys: &'static str, action: Box<dyn Action>, enabled: bool| {
        let label: SharedString = translate(cx, &format!("@asterism.textMenu.{key}"), &[]);
        let editor = editor.clone();
        ContextMenuItem::new(label)
            .disabled(!enabled)
            .end_content(Kbd::new(keys))
            .on_click(move |_, window, cx| {
                let focus = editor.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                window.dispatch_action(action.boxed_clone(), cx);
            })
    };
    let copies = can.is_copyable();
    vec![
        item("cut", "mod+x", Box::new(Cut), copies && can.is_editable()).into(),
        item("copy", "mod+c", Box::new(Copy), copies).into(),
        item("paste", "mod+v", Box::new(Paste), can.is_editable()).into(),
        ContextMenuDivider::new().into(),
        item("selectAll", "mod+a", Box::new(SelectAll), !empty).into(),
    ]
}
