//! Buttons and toggle buttons.

use gpui_asterism::*;

use crate::{Gallery, row};

impl Gallery {
    pub(super) fn buttons(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let clicks = self.clicks;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                row()
                    .child(
                        Button::new("primary", "Primary")
                            .variant(ButtonVariant::Primary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.clicks += 1;
                                cx.notify();
                            })),
                    )
                    .child(Button::new("secondary", "Secondary"))
                    .child(Button::new("ghost", "Ghost").variant(ButtonVariant::Ghost))
                    .child(Button::new("destructive", "Delete").variant(ButtonVariant::Destructive))
                    .child(
                        Button::new("disabled", "Disabled")
                            .variant(ButtonVariant::Primary)
                            .disabled(true),
                    ),
            )
            .child(
                row()
                    .child(Button::new("sm", "Small").size(ElementSize::Sm))
                    .child(Button::new("md", "Medium"))
                    .child(Button::new("lg", "Large").size(ElementSize::Lg))
                    .child(
                        Button::new("elevated", "Elevated")
                            .variant(ButtonVariant::Primary)
                            .elevation(Elevation::Med),
                    )
                    .child(
                        Button::new("inbox", "Inbox")
                            .child(Badge::new(clicks.to_string()).variant(BadgeVariant::Info)),
                    ),
            )
            .child(
                row()
                    .child(Button::new("new", "New").icon("+"))
                    .child(IconButton::new("add", "Add", "+").tooltip("Add an item"))
                    .child(
                        IconButton::new("remove", "Remove", "×")
                            .variant(ButtonVariant::Ghost)
                            .size(ElementSize::Sm)
                            .tooltip("Remove the item"),
                    )
                    .child(
                        Button::new("source", "Astryx source")
                            .variant(ButtonVariant::Ghost)
                            .href("https://github.com/meta/astryx")
                            .tooltip("Opens in your browser"),
                    ),
            )
            .child(
                row()
                    .child(
                        Button::new("saving", "Saving")
                            .variant(ButtonVariant::Primary)
                            .loading(true),
                    )
                    .child(Button::new("refreshing", "Refresh").icon("↻").loading(true))
                    .child(IconButton::new("busy", "Upload", "+").loading(true)),
            )
            .child(
                Text::new(format!("Primary clicked {clicks} times"))
                    .role(TextRole::Supporting)
                    .color(TextColor::Secondary),
            )
            .into_any_element()
    }

    pub(super) fn button_groups(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        row()
            .items_start()
            .child(
                ButtonGroup::new("clipboard", "Clipboard")
                    .child(Button::new("copy", "Copy"))
                    .child(Button::new("cut", "Cut"))
                    .child(Button::new("paste", "Paste")),
            )
            .child(
                ButtonGroup::new("approve", "Approve")
                    .elevation(Elevation::Low)
                    .child(Button::new("allow", "Allow once").variant(ButtonVariant::Primary))
                    .child(
                        IconButton::new("allow-options", "Allow options", "▾")
                            .variant(ButtonVariant::Primary)
                            .tooltip("More ways to allow"),
                    ),
            )
            .child(
                ButtonGroup::new("zoom", "Zoom")
                    .size(ElementSize::Sm)
                    .child(IconButton::new("zoom-in", "Zoom in", "+"))
                    .child(IconButton::new("zoom-out", "Zoom out", "−")),
            )
            .child(
                ButtonGroup::new("history", "History")
                    .orientation(Axis::Vertical)
                    .child(Button::new("undo", "Undo").variant(ButtonVariant::Ghost))
                    .child(Button::new("redo", "Redo").variant(ButtonVariant::Ghost)),
            )
            .child(
                ButtonGroup::new("align", "Alignment")
                    .disabled(true)
                    .child(Button::new("left", "Left"))
                    .child(Button::new("right", "Right")),
            )
            .into_any_element()
    }

    pub(super) fn toggle_buttons(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        row()
            .items_start()
            .child(
                ToggleButton::new("pin", "Pin")
                    .icon("☆")
                    .pressed_icon("★")
                    .pressed(self.pinned)
                    .on_change(cx.listener(|this, pressed: &bool, _, cx| {
                        this.pinned = *pressed;
                        cx.notify();
                    })),
            )
            .child(
                ToggleButtonGroup::new("view-mode", "View mode")
                    .value(self.view_mode.clone())
                    .on_change(cx.listener(|this, value: &[SharedString], _, cx| {
                        this.view_mode = value.to_vec();
                        cx.notify();
                    }))
                    .child(ToggleButton::new("view-list", "List").value("list"))
                    .child(ToggleButton::new("view-grid", "Grid").value("grid"))
                    .child(ToggleButton::new("view-board", "Board").value("board")),
            )
            .child(
                ToggleButtonGroup::new("formatting", "Formatting")
                    .kind(ToggleButtonGroupType::Multiple)
                    .size(ElementSize::Sm)
                    .value(self.formatting.clone())
                    .on_change(cx.listener(|this, value: &[SharedString], _, cx| {
                        this.formatting = value.to_vec();
                        cx.notify();
                    }))
                    .children(
                        [
                            ("bold", "Bold", "B"),
                            ("italic", "Italic", "I"),
                            ("underline", "Underline", "U"),
                        ]
                        .map(|(value, label, icon)| {
                            ToggleButton::new(value, label)
                                .icon(icon)
                                .icon_only(true)
                                .tooltip(label)
                                .value(value)
                        }),
                    ),
            )
            .child(
                ToggleButtonGroup::new("align-text", "Alignment")
                    .orientation(Axis::Vertical)
                    .disabled(true)
                    .value(["left"])
                    .child(ToggleButton::new("align-left", "Left").value("left"))
                    .child(ToggleButton::new("align-center", "Center").value("center")),
            )
            .into_any_element()
    }
}
