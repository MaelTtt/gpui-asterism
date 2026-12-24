//! What a copy button shows after a copy, as Astryx's `useClipboardCopy`.

use std::{sync::Arc, time::Duration};

use gpui::{
    App, ClipboardItem, ElementId, Entity, InteractiveElement as _, IntoElement, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Task, Window,
};

use crate::{aria::Aria as _, mirror::div};

/// Astryx's `COPY_FEEDBACK_MS`: how long a copy button shows its check.
const COPY_FEEDBACK: Duration = Duration::from_millis(1500);

/// Whether a copy button shows its check, and the wait to put it back.
#[derive(Default)]
pub(super) struct Copied {
    shown: bool,
    reset: Option<Task<()>>,
}

impl Copied {
    /// The state of the copy button `id`, kept between frames.
    pub(super) fn of(id: &ElementId, window: &mut Window, cx: &mut App) -> Entity<Self> {
        window.use_keyed_state(
            ElementId::NamedChild(Arc::new(id.clone()), "copied".into()),
            cx,
            |_, _| Self::default(),
        )
    }

    pub(super) fn shown(&self) -> bool {
        self.shown
    }

    /// Write `value` to the clipboard and show the check for
    /// [`COPY_FEEDBACK`].
    pub(super) fn copy(state: &Entity<Self>, value: &str, cx: &mut App) {
        cx.write_to_clipboard(ClipboardItem::new_string(value.to_owned()));
        state.update(cx, |state, cx| {
            state.shown = true;
            state.reset = Some(cx.spawn(async move |state, cx| {
                cx.background_executor().timer(COPY_FEEDBACK).await;
                let _ = state.update(cx, |state, cx| {
                    state.shown = false;
                    cx.notify();
                });
            }));
            cx.notify();
        });
    }
}

/// Says `label` to assistive technology: a button's swapped name alone is
/// not reliably announced.
pub(super) fn announcement(id: ElementId, label: SharedString) -> impl IntoElement {
    announcement_as(id, label, false)
}

/// [`announcement`], which cuts off what is being said if `urgent`.
pub(super) fn announcement_as(
    id: ElementId,
    label: SharedString,
    urgent: bool,
) -> impl IntoElement {
    div()
        .id(ElementId::NamedChild(Arc::new(id), "announce".into()))
        .role(if urgent { Role::Alert } else { Role::Status })
        .aria_label(label)
        .aria_live(urgent)
        .absolute()
        .size_0()
}
