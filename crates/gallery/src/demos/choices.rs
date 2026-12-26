//! Switches, checkboxes and radio buttons.

use gpui_asterism::{prelude::FluentBuilder as _, *};

use crate::Gallery;

impl Gallery {
    pub(super) fn controls(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                Switch::new("notifications", "Notifications")
                    .description("Mentions and replies")
                    .label_tooltip("Sent to this device only.")
                    .checked(self.notifications)
                    .on_change(cx.listener(|this, checked, _, cx| {
                        this.notifications = *checked;
                        cx.notify();
                    })),
            )
            .child(
                Switch::new("compact", "Compact (small)")
                    .size(ControlSize::Sm)
                    .checked(self.compact)
                    .on_change(cx.listener(|this, checked, _, cx| {
                        this.compact = *checked;
                        cx.notify();
                    })),
            )
            .child(
                Switch::new("backups", "Back up nightly")
                    .label_position(SwitchLabelPosition::Start)
                    .label_spacing(SwitchLabelSpacing::Spread)
                    .width(px(280.0))
                    .checked(self.backups)
                    .when(!self.backups, |this| {
                        this.status(InputStatus::warning("Nothing is backed up yet."))
                    })
                    .on_change(cx.listener(|this, checked, _, cx| {
                        this.backups = *checked;
                        cx.notify();
                    })),
            )
            .child(Switch::new("saving", "Saving").checked(true).loading(true))
            .child(
                Switch::new("locked", "Disabled")
                    .checked(true)
                    .disabled(true)
                    .disabled_message("Managed by your organization."),
            )
            .child(Divider::horizontal())
            .child(
                Checkbox::new("both", "Both of these")
                    .checked(self.terms && self.newsletter)
                    .indeterminate(self.terms != self.newsletter)
                    .on_change(cx.listener(|this, checked, _, cx| {
                        this.terms = *checked;
                        this.newsletter = *checked;
                        cx.notify();
                    })),
            )
            .child(
                Checkbox::new("terms", "I accept the terms")
                    .checked(self.terms)
                    .required(true)
                    .description("You can withdraw at any time.")
                    .when(!self.terms, |this| {
                        this.status(InputStatus::error("Accept the terms to continue."))
                    })
                    .width(px(280.0))
                    .on_change(cx.listener(|this, checked, _, cx| {
                        this.terms = *checked;
                        cx.notify();
                    })),
            )
            .child(
                Checkbox::new("newsletter", "Send me the newsletter (small)")
                    .size(ControlSize::Sm)
                    .checked(self.newsletter)
                    .on_change(cx.listener(|this, checked, _, cx| {
                        this.newsletter = *checked;
                        cx.notify();
                    })),
            )
            .child(
                Checkbox::new("syncing", "Syncing")
                    .checked(true)
                    .loading(true),
            )
            .child(
                Checkbox::new("readonly", "Disabled")
                    .disabled(true)
                    .disabled_message("Ask an admin to turn this on."),
            )
            .child(
                Checkbox::new("locked-check", "Disabled, checked")
                    .checked(true)
                    .disabled(true),
            )
            .into_any_element()
    }

    pub(super) fn radios(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                RadioList::new("contact", "Contact me by")
                    .description("We only use it for your orders.")
                    .required(true)
                    .when(self.contact == "sms", |this| {
                        this.status(InputStatus::warning("Texts may cost extra."))
                    })
                    .width(px(280.0))
                    .value(self.contact.clone())
                    .item(RadioListItem::new("email", "Email").description("A daily digest"))
                    .item(RadioListItem::new("sms", "SMS"))
                    .item(RadioListItem::new("post", "Post").disabled(true))
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.contact = value.clone();
                        cx.notify();
                    })),
            )
            .child(
                RadioList::new("density", "Density (small, horizontal)")
                    .size(ControlSize::Sm)
                    .orientation(Axis::Horizontal)
                    .value(self.density.clone())
                    .item(RadioListItem::new("compact", "Compact"))
                    .item(RadioListItem::new("comfortable", "Comfortable"))
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.density = value.clone();
                        cx.notify();
                    })),
            )
            .child(
                RadioList::new("locked-radio", "Disabled")
                    .disabled(true)
                    .disabled_message("Ask an admin to change this.")
                    .value("on")
                    .item(RadioListItem::new("on", "Chosen"))
                    .item(RadioListItem::new("off", "Other")),
            )
            .into_any_element()
    }

    pub(super) fn checkbox_lists(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        const CHANNELS: [&str; 3] = ["email", "sms", "push"];
        let all_channels = CHANNELS
            .iter()
            .all(|c| self.channels.iter().any(|v| v == c));
        let some_channels = !self.channels.is_empty() && !all_channels;
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                CheckboxList::new("channels", "Notify me by")
                    .description("Pick any number of channels.")
                    .width(px(280.0))
                    .value(self.channels.clone())
                    .item(CheckboxListItem::new("email", "Email").description("A daily digest"))
                    .item(CheckboxListItem::new("sms", "SMS"))
                    .item(
                        CheckboxListItem::new("push", "Push")
                            .end_content(Badge::new("New").variant(BadgeVariant::Info)),
                    )
                    .item(CheckboxListItem::new("post", "Post").disabled(true))
                    .on_change(cx.listener(|this, values: &Vec<SharedString>, _, cx| {
                        this.channels = values.clone();
                        cx.notify();
                    })),
            )
            .child(
                CheckboxList::new("channels-all", "Select all (compact, dividers)")
                    .density(ListDensity::Compact)
                    .dividers(true)
                    .width(px(280.0))
                    .item(
                        CheckboxListItem::new("all", "All channels")
                            .checked(all_channels)
                            .indeterminate(some_channels)
                            .on_check(cx.listener(|this, checked: &bool, _, cx| {
                                this.channels = if *checked {
                                    CHANNELS.iter().map(|c| SharedString::from(*c)).collect()
                                } else {
                                    Vec::new()
                                };
                                cx.notify();
                            })),
                    ),
            )
            .child(
                CheckboxList::new("locked-checkboxes", "Disabled")
                    .disabled(true)
                    .disabled_message("Ask an admin to change this.")
                    .value(["on"])
                    .item(CheckboxListItem::new("on", "Chosen"))
                    .item(CheckboxListItem::new("off", "Other")),
            )
            .into_any_element()
    }

    pub(super) fn segmented(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_5()
            .w(px(320.0))
            .child(
                SegmentedControl::new("view", "View")
                    .value(self.view.clone())
                    .item(SegmentedControlItem::new("day", "Day"))
                    .item(SegmentedControlItem::new("week", "Week"))
                    .item(SegmentedControlItem::new("month", "Month"))
                    .item(SegmentedControlItem::new("year", "Year").disabled(true))
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.view = value.clone();
                        cx.notify();
                    })),
            )
            .child(
                SegmentedControl::new("range", "Range")
                    .size(ElementSize::Sm)
                    .layout(SegmentedControlLayout::Fill)
                    .w_full()
                    .value(self.range.clone())
                    .item(SegmentedControlItem::new("7d", "7 days"))
                    .item(SegmentedControlItem::new("30d", "30 days"))
                    .item(SegmentedControlItem::new("90d", "90 days"))
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.range = value.clone();
                        cx.notify();
                    })),
            )
            .child(
                SegmentedControl::new("locked-segments", "Disabled")
                    .size(ElementSize::Lg)
                    .disabled(true)
                    .value("on")
                    .item(SegmentedControlItem::new("on", "On"))
                    .item(SegmentedControlItem::new("off", "Off")),
            )
            .into_any_element()
    }
}
