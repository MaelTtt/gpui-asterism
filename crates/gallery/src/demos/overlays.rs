//! Popovers, tooltips, dialogs, drawers and sheets.

use gpui_asterism::*;

use crate::{Gallery, HOSTS, PICTURES, Page, picture, row};

/// The BottomSheet example's crossings: where to, and when.
const CROSSINGS: [(&str, &str); 3] = [
    ("Gull Island", "Leaves at 9:20, 35 minutes"),
    ("The lighthouse", "Leaves at 10:05, 50 minutes"),
    ("South shore", "Leaves at 11:40, 1 hour 10"),
];

/// Its harbor notices, shown several times over so that they scroll.
const NOTICES: [&str; 4] = [
    "Berth 12 is closed for repairs until Friday.",
    "Strong wind from the west this evening: double your lines.",
    "The fuel dock opens an hour later on Sunday.",
    "Dredging in the north channel: keep to the green buoys.",
];

/// The Lightbox example's captions, one for each of the [`PICTURES`].
const CAPTIONS: [&str; 3] = [
    "Dunes under a setting sun",
    "The lake an hour after dawn. The wind had not come up yet, so the whole ridge stood in the \
     water, upside down, until a single boat crossed it and the picture took ten minutes to come \
     back together.",
    "Pines on a green hill, from the north path",
];

/// A [`picture`] with pixels enough to fill a window.
fn large_picture(svg: &str) -> std::sync::Arc<Image> {
    picture(&svg.replacen("<svg ", "<svg width=\"1200\" height=\"1200\" ", 1))
}

impl Gallery {
    pub(super) fn popovers(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let popover_content = |title: &'static str, body: &'static str| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(Text::new(title).role(TextRole::Label))
                .child(
                    Text::new(body)
                        .role(TextRole::Supporting)
                        .color(TextColor::Secondary),
                )
        };
        let details = self.details;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                row()
                    .child(
                        Popover::new("popover-below", Button::new("below", "Below")).content(
                            popover_content("Below", "Lines up with the trigger's start."),
                        ),
                    )
                    .child(
                        Popover::new("popover-above", Button::new("above", "Above, centered"))
                            .placement(PopoverPlacement::Above)
                            .alignment(PopoverAlignment::Center)
                            .width(px(220.0))
                            .content(popover_content("Above", "A fixed width, centered.")),
                    )
                    .child(
                        Popover::new("popover-end", Button::new("end", "Beside"))
                            .placement(PopoverPlacement::End)
                            .content(popover_content("Beside", "Opens at the trigger's end.")),
                    ),
            )
            .child(
                row()
                    .child(
                        Popover::new(
                            "popover-details",
                            Button::new(
                                "details",
                                if details { "Close details" } else { "Details" },
                            )
                            .variant(ButtonVariant::Primary),
                        )
                        .open(details)
                        .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                            this.details = *open;
                            cx.notify();
                        }))
                        .content(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(popover_content(
                                    "Controlled",
                                    "Escape or a click outside closes it.",
                                ))
                                .child(Button::new("details-done", "Done").size(ElementSize::Sm)),
                        ),
                    )
                    .child(
                        Text::new(if details {
                            "Details open"
                        } else {
                            "Details closed"
                        })
                        .role(TextRole::Supporting)
                        .color(TextColor::Secondary),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn tooltips(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        let tooltip_page = self.page == Page::Components(Some("Tooltip".into()));
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                row()
                    .child(
                        Tooltip::new("tooltip-above", Button::new("tip-above", "Above"))
                            .content("Saves a copy to your drafts"),
                    )
                    .child(
                        Tooltip::new("tooltip-below", Button::new("tip-below", "Below"))
                            .placement(PopoverPlacement::Below)
                            .alignment(PopoverAlignment::Start)
                            .content("Lines up with the trigger's start"),
                    )
                    .child(
                        Tooltip::new("tooltip-end", Button::new("tip-end", "Beside"))
                            .placement(PopoverPlacement::End)
                            .content("Opens at the trigger's end"),
                    ),
            )
            .child(
                row()
                    .child(Text::new("Retention"))
                    .child(InfoTip::new(
                        "info-retention",
                        "Kept for 30 days, then deleted.",
                    ))
                    .child(
                        InfoTip::new("info-large", "Click to pin; Escape closes.")
                            .size(InfoTipSize::Lg),
                    ),
            )
            .child(
                row().child(Text::new("Median latency is")).child(
                    Tooltip::text("tooltip-latency", "120 ms")
                        .content("Measured over the last 24 hours"),
                ),
            )
            .child(
                row()
                    .child(
                        Tooltip::new("tooltip-off", Button::new("tip-off", "Disabled"))
                            .enabled(false)
                            .content("Never shows"),
                    )
                    .child(
                        Tooltip::new(
                            "tooltip-shown",
                            Button::new("tip-shown", "Shown at start")
                                .variant(ButtonVariant::Secondary),
                        )
                        .placement(PopoverPlacement::End)
                        // Only on its own page: an open tooltip escapes the
                        // overview tile that clips its trigger.
                        .default_open(tooltip_page)
                        .content("Hover and leave to hide it"),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn hover_cards(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        let hover_card_page = self.page == Page::Components(Some("HoverCard".into()));
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                row().child(
                    HoverCard::new(
                        "card-profile",
                        Link::new("card-profile-link", "Ada Lovelace"),
                    )
                    // Only on its own page, as the tooltip's: an open card
                    // escapes the overview tile that clips its trigger.
                    .default_open(hover_card_page)
                    .content(
                        VStack::new()
                            .gap(SpacingStep::S1)
                            .child(Heading::new(4, "Ada Lovelace"))
                            .child(
                                Text::new("Wrote the first published program.")
                                    .role(TextRole::Supporting)
                                    .color(TextColor::Secondary),
                            ),
                    ),
                ),
            )
            .child(
                row().child(Text::new("Deployed by")).child(
                    HoverCard::text("card-deploy", "the release bot")
                        .placement(PopoverPlacement::Below)
                        .alignment(PopoverAlignment::Start)
                        .content("Runs every weekday at 09:00 UTC"),
                ),
            )
            .into_any_element()
    }

    pub(super) fn dialogs(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let delete_dialog = self.delete_dialog;
        let rename_dialog = self.rename_dialog;
        // Sets the delete dialog's state when `delete`, else the rename dialog's.
        let set_dialog = |delete: bool| {
            cx.listener(move |this, open: &bool, _, cx| {
                if delete {
                    this.delete_dialog = *open;
                } else {
                    this.rename_dialog = *open;
                }
                cx.notify();
            })
        };
        let dialog_actions = |delete: bool, label: &'static str, variant| {
            let (cancel, confirm) = (set_dialog(delete), set_dialog(delete));
            div()
                .flex()
                .justify_end()
                .gap_2()
                .child(
                    Button::new(SharedString::from(format!("cancel-{label}")), "Cancel")
                        .variant(ButtonVariant::Ghost)
                        .on_click(move |_, window, cx| cancel(&false, window, cx)),
                )
                .child(
                    Button::new(SharedString::from(format!("confirm-{label}")), label)
                        .variant(variant)
                        .on_click(move |_, window, cx| confirm(&false, window, cx)),
                )
        };
        // Astryx's dialog anatomy: a Layout with the header, the content and
        // a footer of actions.
        let dialog_layout = |header: DialogHeader, body: &'static str, footer: LayoutFooter| {
            Layout::new()
                .header(header)
                .content(LayoutContent::new().child(Text::new(body)))
                .footer(footer)
        };
        let opener = |id: &'static str, label: &'static str, delete: bool| {
            let open = set_dialog(delete);
            Button::new(id, label).on_click(move |_, window, cx| open(&true, window, cx))
        };
        row()
            .child(opener("open-delete", "Delete file", true).variant(ButtonVariant::Destructive))
            .child(opener("open-rename", "Rename", false))
            .child(
                Dialog::new("delete-dialog")
                    .open(delete_dialog)
                    .on_open_change(set_dialog(true))
                    .aria_label("Delete file?")
                    .child(dialog_layout(
                        DialogHeader::new("delete-header", "Delete file?")
                            .subtitle("report-final.pdf")
                            .on_open_change(set_dialog(true)),
                        "The file moves to the trash, where it stays for 30 days.",
                        LayoutFooter::new().child(dialog_actions(
                            true,
                            "Delete",
                            ButtonVariant::Destructive,
                        )),
                    )),
            )
            .child(
                Dialog::new("rename-dialog")
                    .open(rename_dialog)
                    .purpose(DialogPurpose::Form)
                    .width(px(360.0))
                    .on_open_change(set_dialog(false))
                    .aria_label("Rename")
                    .child(dialog_layout(
                        DialogHeader::new("rename-header", "Rename")
                            .on_open_change(set_dialog(false))
                            .has_divider(true),
                        "Escape closes this one; a click outside does not.",
                        LayoutFooter::new().has_divider(true).child(dialog_actions(
                            false,
                            "Save",
                            ButtonVariant::Primary,
                        )),
                    )),
            )
            .into_any_element()
    }

    pub(super) fn alerts(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let set_alert = || {
            cx.listener(|this, open: &bool, _, cx| {
                this.alert_open = *open;
                cx.notify();
            })
        };
        let open_alert = set_alert();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                row()
                    .items_center()
                    .child(
                        Button::new("open-alert", "Delete project")
                            .variant(ButtonVariant::Destructive)
                            .on_click(move |_, window, cx| open_alert(&true, window, cx)),
                    )
                    .child(
                        Text::new(match self.alert_deletes {
                            0 => "Nothing deleted yet.".to_owned(),
                            n => format!("Deleted {n} time(s)."),
                        })
                        .color(TextColor::Secondary),
                    ),
            )
            .child(
                AlertDialog::new(
                    "alert",
                    "Delete project?",
                    "Its files and history are removed. This cannot be undone.",
                    "Delete",
                )
                .open(self.alert_open)
                .on_open_change(set_alert())
                .on_action(cx.listener(|this, _, _, cx| {
                    this.alert_deletes += 1;
                    this.alert_open = false;
                    cx.notify();
                })),
            )
            .child(
                AlertDialog::new(
                    "alert-preview",
                    "Discard changes?",
                    "Your edits since the last save are lost.",
                    "Discard",
                )
                .cancel_label("Keep editing")
                .open(true)
                .inline(true),
            )
            .into_any_element()
    }

    pub(super) fn lightboxes(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        row()
            .children(PICTURES.iter().enumerate().map(|(i, (name, alt, svg))| {
                Thumbnail::new(("lightbox-open", i))
                    .src(picture(svg))
                    .alt(*alt)
                    .label(*name)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.lightbox_index = i;
                        this.lightbox_open = true;
                        cx.notify();
                    }))
            }))
            .child(
                Lightbox::new("lightbox")
                    .open(self.lightbox_open)
                    .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                        this.lightbox_open = *open;
                        cx.notify();
                    }))
                    .index(self.lightbox_index)
                    .on_index_change(cx.listener(|this, index: &usize, _, cx| {
                        this.lightbox_index = *index;
                        cx.notify();
                    }))
                    .has_zoom(true)
                    .media(
                        PICTURES
                            .iter()
                            .zip(CAPTIONS)
                            .map(|((_, alt, svg), caption)| {
                                LightboxMedia::new(large_picture(svg), *alt).caption(caption)
                            }),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn drawers(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let open_host = |host: usize| {
            cx.listener(move |this, _, _, cx| {
                this.drawer_host = host;
                this.drawer_open = true;
                cx.notify();
            })
        };
        let set_drawer = || {
            cx.listener(|this, open: &bool, _, cx| {
                this.drawer_open = *open;
                cx.notify();
            })
        };
        let (name, region, status, uptime) = HOSTS[self.drawer_host];
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                row().children(HOSTS.iter().enumerate().map(|(i, (name, ..))| {
                    Button::new(("open-host", i), *name)
                        .variant(ButtonVariant::Secondary)
                        .on_click(open_host(i))
                })),
            )
            .child(
                row()
                    .child(
                        Switch::new("drawer-start", "From the start edge")
                            .checked(self.drawer_start)
                            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                this.drawer_start = *checked;
                                cx.notify();
                            })),
                    )
                    .child(
                        Switch::new("drawer-scrim", "Dim the page")
                            .checked(self.drawer_scrim)
                            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                this.drawer_scrim = *checked;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                Drawer::new("host-drawer", format!("Details: {name}"))
                    .open(self.drawer_open)
                    .on_open_change(set_drawer())
                    .side(if self.drawer_start {
                        DrawerSide::Start
                    } else {
                        DrawerSide::End
                    })
                    .has_scrim(self.drawer_scrim)
                    .child(
                        Layout::new()
                            .header(
                                DrawerHeader::new("host-header", name)
                                    .subtitle(region)
                                    .on_open_change(set_drawer())
                                    .has_divider(true),
                            )
                            .content(
                                LayoutContent::new().child(
                                    MetadataList::new("host-details")
                                        .item(MetadataListItem::new("Status").child(status))
                                        .item(MetadataListItem::new("Region").child(region))
                                        .item(MetadataListItem::new("Uptime").child(uptime)),
                                ),
                            )
                            .footer(
                                LayoutFooter::new().has_divider(true).child(
                                    row()
                                        .child(
                                            Button::new("host-restart", "Restart")
                                                .variant(ButtonVariant::Secondary),
                                        )
                                        .child(Button::new("host-done", "Done").on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.drawer_open = false;
                                                cx.notify();
                                            }),
                                        )),
                                ),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn bottom_sheets(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let set_sheet = |sheet: usize| {
            cx.listener(move |this, open: &bool, _, cx| {
                this.sheets[sheet] = *open;
                cx.notify();
            })
        };
        let show_sheet = |sheet: usize| {
            cx.listener(move |this, _, _, cx| {
                this.sheets[sheet] = true;
                cx.notify();
            })
        };
        let (place, leaves) = CROSSINGS[self.crossing];
        row()
            .child(
                Button::new("open-crossings", "Choose a crossing")
                    .variant(ButtonVariant::Secondary)
                    .on_click(show_sheet(0)),
            )
            .child(
                Button::new("open-notices", "Harbor notices")
                    .variant(ButtonVariant::Secondary)
                    .on_click(show_sheet(2)),
            )
            .child(
                BottomSheet::new("crossings", "Choose a crossing")
                    .open(self.sheets[0])
                    .on_open_change(set_sheet(0))
                    .height(BottomSheetHeight::Hug)
                    .child(
                        VStack::new()
                            .gap(SpacingStep::S3)
                            .child(Heading::new(2, "Choose a crossing"))
                            .child(List::new("crossing-list").items(
                                CROSSINGS.iter().enumerate().map(|(i, (place, leaves))| {
                                    ListItem::new(("crossing", i), *place)
                                        .description(*leaves)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.crossing = i;
                                            this.sheets[1] = true;
                                            cx.notify();
                                        }))
                                }),
                            )),
                    ),
            )
            .child(
                BottomSheet::new("crossing-confirm", "Book this crossing")
                    .open(self.sheets[1])
                    .on_open_change(set_sheet(1))
                    .height(BottomSheetHeight::Hug)
                    .child(
                        VStack::new()
                            .gap(SpacingStep::S3)
                            .child(Heading::new(2, format!("To {place}?")))
                            .child(Text::new(leaves))
                            .child(
                                row()
                                    .child(
                                        Button::new("crossing-book", "Book")
                                            .variant(ButtonVariant::Primary)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.sheets = [false; 3];
                                                cx.notify();
                                            })),
                                    )
                                    .child(Button::new("crossing-back", "Back").on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.sheets[1] = false;
                                            cx.notify();
                                        }),
                                    )),
                            ),
                    ),
            )
            .child(
                BottomSheet::new("notices", "Harbor notices")
                    .open(self.sheets[2])
                    .on_open_change(set_sheet(2))
                    .height(BottomSheetHeight::Tall)
                    .snap_points([0.5, 0.2])
                    .child(
                        VStack::new()
                            .gap(SpacingStep::S3)
                            .child(Heading::new(2, "Harbor notices"))
                            .children((0..5).flat_map(|_| NOTICES).enumerate().map(
                                |(i, notice)| {
                                    Text::new(format!("{}. {notice}", i + 1)).into_any_element()
                                },
                            )),
                    ),
            )
            .into_any_element()
    }
}
