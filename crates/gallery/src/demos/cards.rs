//! Cards, and cards that are chosen.

use gpui_asterism::*;

use crate::{Gallery, row};

impl Gallery {
    pub(super) fn cards(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        row()
            .items_start()
            .children(
                [
                    ("Default", CardVariant::Default, Elevation::None),
                    ("Muted", CardVariant::Muted, Elevation::None),
                    ("Blue", CardVariant::Blue, Elevation::None),
                    ("Elevated", CardVariant::Default, Elevation::High),
                ]
                .map(|(title, variant, elevation)| {
                    Card::new()
                        .variant(variant)
                        .elevation(elevation)
                        .w(px(170.0))
                        .gap_1()
                        .child(Text::new(title).role(TextRole::Label))
                        .child(
                            Text::new("Cards group one item.")
                                .role(TextRole::Supporting)
                                .color(TextColor::Secondary),
                        )
                }),
            )
            .into_any_element()
    }

    pub(super) fn clickable_cards(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        row()
            .items_start()
            .children([
                ClickableCard::new("clickable-open", "Open project")
                    .w(px(200.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.card_opens += 1;
                        cx.notify();
                    }))
                    .child(Text::new("Open project").role(TextRole::Label))
                    .child(
                        Text::new(format!("Opened {} times", self.card_opens))
                            .role(TextRole::Supporting)
                            .color(TextColor::Secondary),
                    )
                    .into_any_element(),
                ClickableCard::new("clickable-docs", "Documentation")
                    .href("https://github.com/facebook/astryx")
                    .variant(CardVariant::Muted)
                    .w(px(200.0))
                    .child(Text::new("Documentation").role(TextRole::Label))
                    .child(
                        Text::new("Opens in your browser")
                            .role(TextRole::Supporting)
                            .color(TextColor::Secondary),
                    )
                    .into_any_element(),
                ClickableCard::new("clickable-team", "Team")
                    .elevation(Elevation::Low)
                    .w(px(200.0))
                    .gap_2()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.card_opens += 1;
                        cx.notify();
                    }))
                    .child(Text::new("Team").role(TextRole::Label))
                    .child(
                        div()
                            .flex()
                            .child(Button::new("clickable-invite", "Invite").size(ElementSize::Sm)),
                    )
                    .into_any_element(),
                ClickableCard::new("clickable-archived", "Archived")
                    .disabled(true)
                    .w(px(200.0))
                    .child(Text::new("Archived").role(TextRole::Label))
                    .child(
                        Text::new("Disabled")
                            .role(TextRole::Supporting)
                            .color(TextColor::Secondary),
                    )
                    .into_any_element(),
            ])
            .into_any_element()
    }

    pub(super) fn selectable_cards(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        row()
            .items_start()
            .children(
                [
                    (
                        "selectable-starter",
                        "Starter",
                        "For small teams",
                        CardVariant::Default,
                    ),
                    (
                        "selectable-pro",
                        "Pro",
                        "For growing teams",
                        CardVariant::Default,
                    ),
                    (
                        "selectable-muted",
                        "Muted",
                        "A muted card",
                        CardVariant::Muted,
                    ),
                    (
                        "selectable-green",
                        "Green",
                        "A hue's own ring",
                        CardVariant::Green,
                    ),
                ]
                .map(|(id, title, note, variant)| {
                    SelectableCard::new(id, title)
                        .variant(variant)
                        .selected(self.selected_cards.contains(id))
                        .on_change(cx.listener(move |this, selected: &bool, _, cx| {
                            if *selected {
                                this.selected_cards.insert(id);
                            } else {
                                this.selected_cards.remove(id);
                            }
                            cx.notify();
                        }))
                        .w(px(170.0))
                        .child(Text::new(title).role(TextRole::Label))
                        .child(
                            Text::new(note)
                                .role(TextRole::Supporting)
                                .color(TextColor::Secondary),
                        )
                        .into_any_element()
                })
                .into_iter()
                .chain([SelectableCard::new("selectable-disabled", "Archived")
                    .selected(true)
                    .disabled(true)
                    .w(px(170.0))
                    .child(Text::new("Archived").role(TextRole::Label))
                    .child(
                        Text::new("Disabled")
                            .role(TextRole::Supporting)
                            .color(TextColor::Secondary),
                    )
                    .into_any_element()]),
            )
            .into_any_element()
    }

    pub(super) fn card_groups(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let plan_card = |value: &'static str, title: &'static str, note: &'static str| {
            SelectableCard::new(value, title)
                .value(value)
                .child(Text::new(title).role(TextRole::Label))
                .child(
                    Text::new(note)
                        .role(TextRole::Supporting)
                        .color(TextColor::Secondary),
                )
        };
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(
                SelectableCardGroup::new("plan", "Plan")
                    .description("Billed monthly; change it any time.")
                    .value(self.plan.clone())
                    .on_change(cx.listener(|this, value: &[SharedString], _, cx| {
                        this.plan = value.to_vec();
                        cx.notify();
                    }))
                    .children(
                        [
                            ("starter", "Starter", "For small teams"),
                            ("pro", "Pro", "For growing teams"),
                            ("enterprise", "Enterprise", "Talk to sales"),
                        ]
                        .map(|(value, title, note)| {
                            plan_card(value, title, note)
                                .disabled(value == "enterprise")
                                .w(px(170.0))
                        }),
                    ),
            )
            .child(
                SelectableCardGroup::new("support", "Support")
                    .description("Optional; choose it again to clear it.")
                    .kind(SelectableCardGroupType::SingleClearable)
                    .value(self.support.clone())
                    .on_change(cx.listener(|this, value: &[SharedString], _, cx| {
                        this.support = value.to_vec();
                        cx.notify();
                    }))
                    .children(
                        [
                            ("priority", "Priority", "Answers within an hour"),
                            ("dedicated", "Dedicated", "A named engineer"),
                        ]
                        .map(|(value, title, note)| plan_card(value, title, note).w(px(170.0))),
                    ),
            )
            .child(
                SelectableCardGroup::new("addons", "Add-ons")
                    .kind(SelectableCardGroupType::Multiple)
                    .orientation(Axis::Vertical)
                    .value(self.addons.clone())
                    .on_change(cx.listener(|this, value: &[SharedString], _, cx| {
                        this.addons = value.to_vec();
                        cx.notify();
                    }))
                    .children(
                        [
                            ("backups", "Backups", "Daily, kept for 30 days"),
                            ("support", "Priority support", "Answers within an hour"),
                        ]
                        .map(|(value, title, note)| plan_card(value, title, note).w(px(260.0))),
                    ),
            )
            .into_any_element()
    }
}
