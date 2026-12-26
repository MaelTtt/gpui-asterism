//! Banners and toasts.

use gpui_asterism::{prelude::FluentBuilder as _, *};

use crate::Gallery;

impl Gallery {
    pub(super) fn banners(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .when(!self.welcome_dismissed, |this| {
                this.child(
                    Banner::new("welcome", BannerStatus::Info, "Welcome back")
                        .dismissable(true)
                        .on_dismiss(cx.listener(|this, _, _, cx| {
                            this.welcome_dismissed = true;
                            cx.notify();
                        })),
                )
            })
            .child(
                Banner::new("storage", BannerStatus::Warning, "Storage almost full")
                    .description("You have used 90% of your storage.")
                    .end_content(
                        Button::new("upgrade", "Upgrade")
                            .variant(ButtonVariant::Ghost)
                            .size(ElementSize::Sm),
                    ),
            )
            .child(
                Banner::new("errors", BannerStatus::Error, "Multiple errors found")
                    .description("Fix these issues to continue.")
                    .open(self.details_open)
                    .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                        this.details_open = *open;
                        cx.notify();
                    }))
                    .child(Text::new("The email address is invalid."))
                    .child(Text::new("The password is too short.")),
            )
            .child(
                Banner::new("deployed", BannerStatus::Success, "Deployed")
                    .container(BannerContainer::Section)
                    .elevation(Elevation::Med),
            )
            .into_any_element()
    }

    pub(super) fn toasts(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .when(self.archived_toast, |this| {
                this.child(
                    Toast::new("toast-archived", "Conversation archived")
                        .auto_hide(false)
                        .end_content(
                            Button::new("toast-archived-undo", "Undo")
                                .variant(ButtonVariant::Secondary)
                                .size(ElementSize::Sm)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.archived_toast = false;
                                    cx.notify();
                                })),
                        )
                        .on_dismiss(cx.listener(|this, _: &ToastDismissReason, _, cx| {
                            this.archived_toast = false;
                            cx.notify();
                        })),
                )
            })
            .when(self.error_toast, |this| {
                this.child(
                    Toast::new("toast-error", "Couldn't send the message")
                        .kind(ToastType::Error)
                        .on_dismiss(cx.listener(|this, _: &ToastDismissReason, _, cx| {
                            this.error_toast = false;
                            cx.notify();
                        })),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("toast-show", "Show a toast").on_click(|_, _, cx| {
                            // The Undo button dismisses the toast it sits in,
                            // whose handle exists only once it is shown.
                            let handle =
                                std::rc::Rc::new(std::cell::Cell::new(None::<ToastHandle>));
                            let undo = handle.clone();
                            let shown = show_toast(
                                ToastOptions::new("Draft deleted").end_content(move |_, _| {
                                    let undo = undo.clone();
                                    Button::new("toast-show-undo", "Undo")
                                        .variant(ButtonVariant::Secondary)
                                        .size(ElementSize::Sm)
                                        .on_click(move |_, _, cx| {
                                            if let Some(handle) = undo.get() {
                                                handle.dismiss(cx);
                                            }
                                        })
                                        .into_any_element()
                                }),
                                cx,
                            );
                            handle.set(Some(shown));
                        }),
                    )
                    .child(
                        Button::new("toast-show-error", "Show an error")
                            .variant(ButtonVariant::Secondary)
                            .on_click(|_, _, cx| {
                                show_toast(
                                    ToastOptions::new("Upload failed for two files")
                                        .kind(ToastType::Error),
                                    cx,
                                );
                            }),
                    )
                    .when(!self.archived_toast || !self.error_toast, |this| {
                        this.child(
                            Button::new("toast-reset", "Show the cards again")
                                .variant(ButtonVariant::Ghost)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.archived_toast = true;
                                    this.error_toast = true;
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .into_any_element()
    }
}
