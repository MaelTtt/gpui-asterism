//! Menus.

use gpui_asterism::*;

use crate::{Gallery, row};

impl Gallery {
    pub(super) fn context_menus(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        // Records which action of the actions menu ran.
        let act = |action: &'static str| {
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.last_action = action.into();
                cx.notify();
            })
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                ContextMenu::new("context-file")
                    .label("File actions")
                    .item(ContextMenuItem::new("Open").on_click(act("Open")))
                    .item(
                        ContextMenuItem::new("Rename")
                            .end_content(Kbd::new("F2"))
                            .on_click(act("Rename")),
                    )
                    .item(
                        ContextMenuSubMenu::new("Move to")
                            .child(ContextMenuItem::new("Inbox").on_click(act("Move to Inbox")))
                            .child(
                                ContextMenuItem::new("Archive").on_click(act("Move to Archive")),
                            ),
                    )
                    .item(ContextMenuItem::new("Share").disabled(true))
                    .item(ContextMenuDivider::new())
                    .item(
                        ContextMenuItem::new("Delete")
                            .variant(DropdownMenuItemVariant::Destructive)
                            .on_click(act("Delete")),
                    )
                    .w_full()
                    .child(
                        Card::new().child(
                            div()
                                .flex()
                                .flex_col()
                                .items_start()
                                .gap_2()
                                .child(Text::new("report-final.pdf"))
                                .child(
                                    Text::new(
                                        "Right-click anywhere on this card, or focus the \
                                     button and press Shift-F10.",
                                    )
                                    .color(TextColor::Secondary),
                                )
                                .child(
                                    Button::new("context-file-button", "Details")
                                        .variant(ButtonVariant::Secondary)
                                        .size(ElementSize::Sm)
                                        .on_click(act("Details")),
                                ),
                        ),
                    ),
            )
            .child(
                Text::new(SharedString::from(format!(
                    "Last action: {}.",
                    self.last_action
                )))
                .color(TextColor::Secondary),
            )
            .into_any_element()
    }

    pub(super) fn menus(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        // Records which action of the actions menu ran.
        let act = |action: &'static str| {
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.last_action = action.into();
                cx.notify();
            })
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                row()
                    .child(
                        DropdownMenu::new("menu-actions")
                            .button(Button::new("menu-actions-button", "Actions"))
                            .child(DropdownMenuItem::new("Edit").on_click(act("Edit")))
                            .child(
                                DropdownMenuItem::new("Duplicate")
                                    .description("Makes a copy beside it")
                                    .on_click(act("Duplicate")),
                            )
                            .child(DropdownMenuItem::new("Share").disabled(true))
                            .child(
                                DropdownMenuSubMenu::new("Move to")
                                    .child(
                                        DropdownMenuItem::new("Inbox")
                                            .on_click(act("Move to Inbox")),
                                    )
                                    .child(
                                        DropdownMenuItem::new("Archive")
                                            .on_click(act("Move to Archive")),
                                    )
                                    .child(
                                        DropdownMenuSubMenu::new("Project")
                                            .child(
                                                DropdownMenuItem::new("Design")
                                                    .on_click(act("Move to Design")),
                                            )
                                            .child(
                                                DropdownMenuItem::new("Core")
                                                    .on_click(act("Move to Core")),
                                            ),
                                    ),
                            )
                            .child(DropdownMenuDivider::new())
                            .child(
                                DropdownMenuItem::new("Delete")
                                    .variant(DropdownMenuItemVariant::Destructive)
                                    .on_click(act("Delete")),
                            ),
                    )
                    .child(
                        DropdownMenu::new("menu-columns")
                            .button(
                                Button::new("menu-columns-button", "Columns")
                                    .variant(ButtonVariant::Ghost),
                            )
                            .child(
                                DropdownMenuCheckboxItem::new("Owner")
                                    .checked(self.show_owner)
                                    .on_change(cx.listener(|this, show: &bool, _, cx| {
                                        this.show_owner = *show;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                DropdownMenuCheckboxItem::new("Size")
                                    .description("In bytes")
                                    .checked(self.show_size)
                                    .on_change(cx.listener(|this, show: &bool, _, cx| {
                                        this.show_size = *show;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        DropdownMenu::new("menu-sort")
                            .button(
                                Button::new("menu-sort-button", "Sort")
                                    .size(ElementSize::Sm)
                                    .variant(ButtonVariant::Primary),
                            )
                            .child(
                                DropdownMenuGroup::new().title("Order").child(
                                    DropdownMenuRadioGroup::new("Order")
                                        .value(self.sort.clone())
                                        .on_change(cx.listener(
                                            |this, sort: &SharedString, _, cx| {
                                                this.sort = sort.clone();
                                                cx.notify();
                                            },
                                        ))
                                        .child(DropdownMenuRadioItem::new("newest", "Newest first"))
                                        .child(DropdownMenuRadioItem::new("oldest", "Oldest first"))
                                        .child(DropdownMenuRadioItem::new("name", "By name")),
                                ),
                            ),
                    )
                    .child(
                        DropdownMenu::new("menu-more")
                            .button(
                                Button::new("menu-more-button", "More")
                                    .icon("⋯")
                                    .icon_only(true)
                                    .variant(ButtonVariant::Ghost),
                            )
                            .alignment(PopoverAlignment::End)
                            .menu_width(px(200.0))
                            .footer(Text::new("Version 0.7").color(TextColor::Secondary))
                            .child(DropdownMenuItem::new("Docs").href("https://astryx.design"))
                            .child(
                                DropdownMenuSubMenu::new("Language")
                                    .presentation(DropdownMenuSubMenuPresentation::DrillIn)
                                    .child(
                                        DropdownMenuItem::new("English").on_click(act("English")),
                                    )
                                    .child(
                                        DropdownMenuItem::new("Français").on_click(act("Français")),
                                    ),
                            )
                            .child(
                                DropdownMenuItem::new("Report an issue").on_click(act("Report")),
                            ),
                    )
                    .child(
                        MoreMenu::new("menu-overflow")
                            .child(DropdownMenuItem::new("Rename").on_click(act("Rename")))
                            .child(DropdownMenuItem::new("Pin").on_click(act("Pin")))
                            .child(DropdownMenuDivider::new())
                            .child(
                                DropdownMenuItem::new("Remove")
                                    .variant(DropdownMenuItemVariant::Destructive)
                                    .on_click(act("Remove")),
                            ),
                    ),
            )
            .child(
                Text::new(SharedString::from(format!(
                    "Last action: {}. Columns: owner {}, size {}. Sort: {}.",
                    self.last_action,
                    if self.show_owner { "on" } else { "off" },
                    if self.show_size { "on" } else { "off" },
                    self.sort,
                )))
                .color(TextColor::Secondary),
            )
            .into_any_element()
    }
}
