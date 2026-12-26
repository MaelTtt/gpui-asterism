//! Selectors and transfer lists.

use std::rc::Rc;

use gpui_asterism::{prelude::FluentBuilder as _, *};

use crate::{Gallery, row};

/// The columns the transfer lists move.
fn voyage_columns() -> [TransferListOption; 7] {
    [
        TransferListOption::new("ship", "Ship")
            .transfer_disabled(true)
            .disabled_message("Always shown"),
        TransferListOption::new("status", "Status"),
        TransferListOption::new("captain", "Captain").group("People"),
        TransferListOption::new("crew", "Crew").group("People"),
        TransferListOption::new("passengers", "Passengers").group("People"),
        TransferListOption::new("departs", "Departs").group("Dates"),
        TransferListOption::new("arrives", "Arrives").group("Dates"),
    ]
}

impl Gallery {
    pub(super) fn transfer_list_selectors(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                TransferListSelector::new("columns-staged", "Voyage columns")
                    .description("Shown once you apply them.")
                    .options(voyage_columns())
                    .value(self.columns.clone())
                    .commit_behavior(TransferListCommitBehavior::Staged)
                    .width(px(320.0))
                    .has_search(true)
                    .has_select_all(true)
                    .has_clear(true)
                    // A staged move comes with the other changes.
                    .reorderable(Reorderable::new(|_, _, _| {}).is_reorderable(|key| key != "ship"))
                    .on_change(cx.listener(|this, columns: &[SharedString], _, cx| {
                        this.columns = columns.to_vec();
                        cx.notify();
                    })),
            )
            .child(
                TransferListSelector::new("columns-wide", "Printed columns")
                    .options(voyage_columns())
                    .value(self.columns.clone())
                    .on_change(cx.listener(|this, columns: &[SharedString], _, cx| {
                        this.columns = columns.to_vec();
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    pub(super) fn transfer_lists(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let reorderable = Reorderable::new(cx.listener(|this, step: &ReorderMove, _, cx| {
            let columns = &mut this.columns;
            if let Some(at) = columns.iter().position(|column| *column == step.key) {
                let column = columns.remove(at);
                columns.insert(step.to, column);
                cx.notify();
            }
        }))
        .is_reorderable(|key| key != "ship");
        div()
            .w(px(680.0))
            .max_w_full()
            .child(
                TransferList::new("voyage-columns", "Voyage columns")
                    .description("Choose the columns to show, and their order.")
                    .options(voyage_columns())
                    .value(self.columns.clone())
                    .has_search(true)
                    .has_select_all(true)
                    .has_clear(true)
                    .reorderable(reorderable)
                    .on_change(cx.listener(|this, columns: &[SharedString], _, cx| {
                        this.columns = columns.to_vec();
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    pub(super) fn complex_selectors(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let this = cx.entity().downgrade();
        let mooring = self.mooring.clone();
        let berths = move |close: Rc<dyn Fn(&mut Window, &mut App)>| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(["North", "South"].map(|quay| {
                    row()
                        .child(div().w(px(56.0)).child(Text::new(quay)))
                        .children((1..=4).map(|number| {
                            let name = SharedString::from(format!("{quay} {number}"));
                            let (this, close) = (this.clone(), close.clone());
                            Button::new(name.clone(), name.clone())
                                .size(ElementSize::Sm)
                                .variant(if name == mooring {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Secondary
                                })
                                .on_click(move |_, window, cx| {
                                    let _ = this.update(cx, |this, cx| {
                                        this.mooring = name.clone();
                                        cx.notify();
                                    });
                                    close(window, cx);
                                })
                        }))
                }))
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w(px(320.0))
            .child(
                ComplexSelector::new("berth", "Berth")
                    .description("Where the ship ties up tonight.")
                    .trigger_label(self.mooring.clone())
                    .content({
                        let berths = berths.clone();
                        move |close, _, _| berths(close)
                    }),
            )
            .child(
                row()
                    .child(
                        ComplexSelector::new("berth-secondary", "Berth")
                            .label_hidden(true)
                            .variant(SelectorVariant::Secondary)
                            .trigger_label(self.mooring.clone())
                            .width(px(160.0))
                            .content({
                                let berths = berths.clone();
                                move |close, _, _| berths(close)
                            }),
                    )
                    .child(
                        ComplexSelector::new("berth-ghost", "Berth")
                            .label_hidden(true)
                            .variant(SelectorVariant::Ghost)
                            .trigger_label(self.mooring.clone())
                            .content(move |close, _, _| berths(close)),
                    ),
            )
            .child(
                ComplexSelector::new("berth-disabled", "Winter berth")
                    .disabled(true)
                    .disabled_message("The harbor master assigns it"),
            )
            .into_any_element()
    }

    pub(super) fn selectors(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w(px(320.0))
            .child(
                Selector::new("sel-fruit", "Favorite food")
                    .description("Sections, descriptions and a clear button.")
                    .has_clear(true)
                    .when_some(self.fruit.clone(), Selector::value)
                    .options([
                        SelectorEntry::Section(SelectorSection::new().title("Fruit").options([
                            SelectorOption::new("apple", "Apple").description("Crisp and sweet"),
                            SelectorOption::new("banana", "Banana"),
                            SelectorOption::new("pear", "Pear").disabled(true),
                        ])),
                        SelectorEntry::Divider,
                        SelectorEntry::Section(
                            SelectorSection::new()
                                .title("Grain")
                                .options([SelectorOption::new("oats", "Oats")]),
                        ),
                    ])
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.fruit = Some(value.clone());
                        cx.notify();
                    }))
                    .on_clear(cx.listener(|this, _, _, cx| {
                        this.fruit = None;
                        cx.notify();
                    })),
            )
            .child(
                Selector::new("sel-tz", "Timezone (searchable)")
                    .has_search(true)
                    .when_some(self.timezone.clone(), Selector::value)
                    .options([
                        SelectorOption::new("utc", "UTC"),
                        SelectorOption::new("est", "Eastern (US)"),
                        SelectorOption::new("pst", "Pacific (US)"),
                        SelectorOption::new("cet", "Central European"),
                        SelectorOption::new("jst", "Japan Standard"),
                    ])
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.timezone = Some(value.clone());
                        cx.notify();
                    })),
            )
            .child(
                row()
                    .child(
                        Selector::new("sel-sort", "Sort")
                            .label_hidden(true)
                            .variant(SelectorVariant::Secondary)
                            .value(self.sort_by.clone())
                            .options(["Newest", "Oldest", "Name"])
                            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                                this.sort_by = value.clone();
                                cx.notify();
                            })),
                    )
                    .child(
                        Selector::new("sel-sort-ghost", "Sort ghost")
                            .label_hidden(true)
                            .variant(SelectorVariant::Ghost)
                            .value(self.sort_by.clone())
                            .options(["Newest", "Oldest", "Name"])
                            .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                                this.sort_by = value.clone();
                                cx.notify();
                            })),
                    ),
            )
            .child({
                let person = |option: &SelectorOption, _: &mut Window, _: &mut App| {
                    let name = option.label().clone();
                    HStack::new()
                        .gap(SpacingStep::S2)
                        .v_align(StackAlign::Center)
                        .child(
                            Avatar::new(name.clone())
                                .name(name.clone())
                                .size(AvatarSize::Xsm),
                        )
                        .child(Text::new(name))
                };
                Selector::new("sel-reviewer", "Reviewer")
                    .value(self.reviewer.clone())
                    .options(["Ada Lovelace", "Alan Turing", "Grace Hopper"])
                    .render_option(person)
                    .render_value(person)
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        this.reviewer = value.clone();
                        cx.notify();
                    }))
            })
            .child(
                Selector::new("sel-status", "Workspace")
                    .size(ElementSize::Sm)
                    .status(InputStatus::error("Pick a workspace."))
                    .options(["Design", "Core"]),
            )
            .child(
                Selector::new("sel-region", "Region")
                    .size(ElementSize::Sm)
                    .disabled(true)
                    .disabled_message("Set by your organization's admin")
                    .options(["Europe", "Americas"])
                    .value("Europe"),
            )
            .into_any_element()
    }

    pub(super) fn multi_selectors(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let pick_teams = || {
            cx.listener(|this, value: &[SharedString], _, cx| {
                this.teams = value.to_vec();
                cx.notify();
            })
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w(px(320.0))
            .child(
                MultiSelector::new("multi-teams", "Teams")
                    .description("Search, select all, or type a new name to add it.")
                    .has_search(true)
                    .has_select_all(true)
                    .has_clear(true)
                    .has_create(true)
                    .value(self.teams.clone())
                    .options(self.team_options.clone())
                    .on_create(cx.listener(|this, name: &SharedString, _, cx| {
                        this.team_options.push(name.clone());
                        cx.notify();
                    }))
                    .on_change(pick_teams()),
            )
            .child(
                MultiSelector::new("multi-badges", "Teams as badges")
                    .trigger_display(MultiSelectorTriggerDisplay::Badges)
                    .max_badges(2)
                    .value(self.teams.clone())
                    .options(self.team_options.clone())
                    .on_change(pick_teams()),
            )
            .child(
                row()
                    .child(
                        MultiSelector::new("multi-labels", "Teams by name")
                            .label_hidden(true)
                            .variant(SelectorVariant::Secondary)
                            .trigger_display(MultiSelectorTriggerDisplay::Labels)
                            .value(self.teams.clone())
                            .options(self.team_options.clone())
                            .on_change(pick_teams()),
                    )
                    .child(
                        MultiSelector::new("multi-ghost", "Teams, ghost")
                            .label_hidden(true)
                            .variant(SelectorVariant::Ghost)
                            .value(self.teams.clone())
                            .options(self.team_options.clone())
                            .on_change(pick_teams()),
                    )
                    .child(
                        MultiSelector::new("multi-own", "Teams, own button")
                            .has_search(true)
                            .value(self.teams.clone())
                            .options(self.team_options.clone())
                            .on_change(pick_teams())
                            .render_trigger(|open, _, _| {
                                IconButton::new(
                                    "multi-own-button",
                                    "Filter teams",
                                    Icon::new(IconName::Funnel),
                                )
                                .selected(open)
                            }),
                    ),
            )
            .child(
                MultiSelector::new("multi-disabled", "Regions")
                    .size(ElementSize::Sm)
                    .disabled(true)
                    .disabled_message("Set by your organization's admin")
                    .value(["Europe", "Asia"])
                    .options(["Europe", "Americas", "Asia"]),
            )
            .into_any_element()
    }
}
