use std::{rc::Rc, sync::Arc};

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, IntoElement, ParentElement as _, Pixels, RenderOnce,
    SharedString, Styled as _, Window, prelude::FluentBuilder as _, px,
};

use crate::mirror::div;

use super::{
    Button, ButtonVariant, Dialog, DialogPurpose, Layout, LayoutContent, LayoutFooter,
    dialog::AlertRole, wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    aria::read_as,
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// Astryx's small screen (`SMALL_SCREEN_QUERY`, `max-width: 640px`), where
/// the actions stack with the action above Cancel.
const SMALL_SCREEN: f32 = 640.0;

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type ActionHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A confirmation for a destructive or irreversible action, as Astryx's
/// `AlertDialog`: a modal [`Dialog`] with a title, a description of the
/// consequence, Cancel and the action.
///
/// The dialog is controlled: it shows while [`open`](Self::open) says so.
/// Cancel and Escape report `false` through
/// [`on_open_change`](Self::on_open_change); a click on the backdrop does
/// nothing. Opening focuses Cancel, the least destructive choice. The
/// action runs [`on_action`](Self::on_action) and leaves the dialog open:
/// close it when the action is done. Assistive technology announces an
/// alert dialog named by the title and described by the description.
///
/// ```no_run
/// # use gpui_asterism::*;
/// AlertDialog::new("delete", "Delete file?", "This cannot be undone.", "Delete")
///     .open(true)
///     .on_open_change(|open, _, _| println!("open: {open}"))
///     .on_action(|_, _, _| println!("deleted"));
/// ```
#[derive(IntoElement)]
pub struct AlertDialog {
    id: ElementId,
    open: bool,
    on_open_change: Option<OpenChange>,
    title: SharedString,
    description: SharedString,
    action_label: SharedString,
    on_action: Option<ActionHandler>,
    cancel_label: Option<SharedString>,
    action_variant: ButtonVariant,
    action_loading: bool,
    width: Option<Pixels>,
    inline: bool,
}

impl AlertDialog {
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        description: impl Into<SharedString>,
        action_label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            open: false,
            on_open_change: None,
            title: title.into(),
            description: description.into(),
            action_label: action_label.into(),
            on_action: None,
            cancel_label: None,
            action_variant: ButtonVariant::Destructive,
            action_loading: false,
            width: None,
            inline: false,
        }
    }

    /// Shows the dialog while `open`.
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Called with `false` on Cancel and Escape, by reference so
    /// `cx.listener` fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Called when the action button is pressed. The dialog stays open.
    #[must_use]
    pub fn on_action(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }

    /// The cancel button's label, "Cancel" (translated) by default.
    #[must_use]
    pub fn cancel_label(mut self, label: impl Into<SharedString>) -> Self {
        self.cancel_label = Some(label.into());
        self
    }

    /// The action button's variant, destructive by default.
    #[must_use]
    pub fn action_variant(mut self, variant: ButtonVariant) -> Self {
        self.action_variant = variant;
        self
    }

    /// Shows a spinner in the action button, which takes no press meanwhile.
    #[must_use]
    pub fn action_loading(mut self, loading: bool) -> Self {
        self.action_loading = loading;
        self
    }

    /// The preferred width, 400 pixels by default, as [`Dialog::width`].
    #[must_use]
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Draws the open dialog where it is written, without modal behavior,
    /// as [`Dialog::inline`]: for previews.
    #[must_use]
    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }
}

impl RenderOnce for AlertDialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let child =
            |name: &'static str| ElementId::NamedChild(Arc::new(self.id.clone()), name.into());
        let cancel_focus = window
            .use_keyed_state(child("cancel-focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let cancel_label = self
            .cancel_label
            .unwrap_or_else(|| translate(cx, "@astryx.alertDialog.cancel", &[]));
        // Astryx keeps the destructive action above Cancel on a small screen,
        // where the actions stack and fill the row.
        let stacked = window.viewport_size().width <= px(SMALL_SCREEN);
        let fit = move |button: Button| {
            button
                .min_w_0()
                .max_w_full()
                .when(stacked, |this| this.w_full())
        };
        let on_open_change = self.on_open_change.clone();
        let cancel = fit(Button::new(child("cancel"), cancel_label)
            .variant(ButtonVariant::Ghost)
            .focus_handle(cancel_focus.clone()))
        .when_some(on_open_change, |this, handler| {
            this.on_click(move |_, window, cx| handler(&false, window, cx))
        });
        let action = fit(Button::new(child("action"), self.action_label)
            .variant(self.action_variant)
            .loading(self.action_loading))
        .when_some(self.on_action, |this, handler| {
            this.on_click(move |event, window, cx| handler(event, window, cx))
        });
        let actions = if stacked {
            [action.into_any_element(), cancel.into_any_element()]
        } else {
            [cancel.into_any_element(), action.into_any_element()]
        };
        let body = AlertBody {
            id: self.id.clone(),
            title: self.title.clone(),
            description: self.description.clone(),
            stacked,
            actions,
        };
        Dialog::new(self.id)
            .open(self.open)
            .inline(self.inline)
            .purpose(DialogPurpose::Form)
            .when_some(self.width, Dialog::width)
            .aria_label(self.title)
            .alert(AlertRole {
                description: self.description,
                initial_focus: cancel_focus,
            })
            .when_some(self.on_open_change, |this, handler| {
                this.on_open_change(move |open, window, cx| handler(open, window, cx))
            })
            .child(body)
    }
}

/// The dialog's Layout, built inside the dialog so it reads the tokens the
/// dialog's theme rules scope.
#[derive(IntoElement)]
struct AlertBody {
    id: ElementId,
    title: SharedString,
    description: SharedString,
    stacked: bool,
    actions: [AnyElement; 2],
}

impl RenderOnce for AlertBody {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let child =
            |name: &'static str| ElementId::NamedChild(Arc::new(self.id.clone()), name.into());
        // The title and description look like a level 2 heading and
        // secondary body text, but carry only their own theme targets. The
        // title is an `h2`, which Astryx's reset sets in the heading font.
        let title_tokens = scoped_tokens(&t, Component::AlertDialogTitle, &[], cx);
        let title = div()
            .font_stack(cx.theme().heading_font())
            .text_color(
                title_tokens
                    .as_ref()
                    .unwrap_or(&t)
                    .color
                    .text_primary
                    .hsla(),
            )
            .type_style(&t.text.heading_2)
            .child(wrapped_text(self.title.clone()));
        let title = read_as(title, &self.title, Some(2), window, cx);
        let description_tokens = scoped_tokens(&t, Component::AlertDialogDescription, &[], cx);
        let description = div()
            .text_color(
                description_tokens
                    .as_ref()
                    .unwrap_or(&t)
                    .color
                    .text_secondary
                    .hsla(),
            )
            .type_style(&t.text.body)
            .child(wrapped_text(self.description).read(window, cx));
        let [first, second] = self.actions;
        let actions = div()
            .flex()
            .gap(px(t.space.s2))
            .map(|this| {
                if self.stacked {
                    this.flex_col().items_stretch()
                } else {
                    this.flex_row().flex_wrap().justify_end()
                }
            })
            .child(first)
            .child(second);
        Layout::new()
            .content(
                LayoutContent::new()
                    .id(child("content"))
                    .child(scope(title_tokens, title))
                    .child(scope(description_tokens, description)),
            )
            .footer(LayoutFooter::new().id(child("footer")).child(actions))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alert_dialog_builder() {
        let dialog = AlertDialog::new("a", "Delete?", "Gone for good.", "Delete")
            .open(true)
            .on_open_change(|_, _, _| {})
            .on_action(|_, _, _| {})
            .cancel_label("Keep")
            .action_variant(ButtonVariant::Primary)
            .action_loading(true)
            .width(px(520.0))
            .inline(true);
        assert!(dialog.open && dialog.inline && dialog.action_loading);
        assert!(dialog.on_open_change.is_some() && dialog.on_action.is_some());
        assert_eq!(dialog.title.as_ref(), "Delete?");
        assert_eq!(dialog.description.as_ref(), "Gone for good.");
        assert_eq!(dialog.action_label.as_ref(), "Delete");
        assert_eq!(dialog.cancel_label.as_deref(), Some("Keep"));
        assert_eq!(dialog.action_variant, ButtonVariant::Primary);
        assert_eq!(dialog.width, Some(px(520.0)));
        let plain = AlertDialog::new("b", "T", "D", "A");
        assert_eq!(plain.action_variant, ButtonVariant::Destructive);
        assert!(!plain.open && !plain.inline && plain.cancel_label.is_none());
    }
}
