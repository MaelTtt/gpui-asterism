//! Fields and palettes that search.

use gpui_asterism::{prelude::FluentBuilder as _, *};

use crate::{Gallery, row};

/// A row of the PowerSearch example.
struct Voyage {
    ship: &'static str,
    status: &'static str,
    crew: i64,
    has_cargo: bool,
}

const VOYAGES: [Voyage; 5] = [
    Voyage::new("Northern Light", "sea", 24, true),
    Voyage::new("Albatross", "port", 9, false),
    Voyage::new("Morning Star", "sea", 12, false),
    Voyage::new("Northwind", "late", 31, true),
    Voyage::new("Kittiwake", "port", 6, true),
];

impl Voyage {
    const fn new(ship: &'static str, status: &'static str, crew: i64, has_cargo: bool) -> Self {
        Self {
            ship,
            status,
            crew,
            has_cargo,
        }
    }

    fn matches(&self, filter: &PowerSearchFilter) -> bool {
        use PowerSearchValue as Value;
        match (filter.operator.as_ref(), &filter.value) {
            ("contains", Value::String(text)) => {
                self.ship.to_lowercase().contains(&text.to_lowercase())
            }
            ("is", Value::String(text)) => self.ship.eq_ignore_ascii_case(text),
            ("is", Value::Enum(status)) => self.status == status.as_ref(),
            ("is_not", Value::Enum(status)) => self.status != status.as_ref(),
            ("is_any_of", Value::EnumList(any)) => any.iter().any(|s| s == self.status),
            ("is_none_of", Value::EnumList(none)) => none.iter().all(|s| s != self.status),
            ("over", Value::Integer(crew)) => self.crew > *crew,
            ("under", Value::Integer(crew)) => self.crew < *crew,
            ("is_true", _) => self.has_cargo,
            ("is_false", _) => !self.has_cargo,
            _ => true,
        }
    }
}

impl Gallery {
    pub(super) fn typeaheads(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let people = [
            ("ada", "Ada Lovelace", "Pilot"),
            ("alan", "Alan Turing", "Signals"),
            ("grace", "Grace Hopper", "Harbor master"),
            ("katherine", "Katherine Johnson", "Navigator"),
        ];
        let role = move |id: &str| people.iter().find(|(name, ..)| *name == id).map(|p| p.2);
        let berths = [
            (
                "North harbor",
                ["N1 Fuel dock", "N2 Long pier", "N3 Slipway"],
            ),
            (
                "South harbor",
                ["S1 Ferry stage", "S2 Fish market", "S3 Marina"],
            ),
        ];
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w(px(320.0))
            .child(
                Typeahead::new(
                    "on-watch",
                    "On watch",
                    people.map(|(id, name, role)| SearchableItem::new(id, name).keywords([role])),
                )
                .description("Search by name or role.")
                .value(self.on_watch.clone())
                .on_change(cx.listener(|this, person: &Option<_>, _, cx| {
                    this.on_watch.clone_from(person);
                    cx.notify();
                }))
                .render_item(move |person, _, _| {
                    let avatar = Avatar::new(format!("on-watch-{}", person.id()))
                        .name(person.label().clone())
                        .size(AvatarSize::Sm);
                    let item = TypeaheadItem::new(person).icon(avatar);
                    match role(person.id()) {
                        Some(role) => item.description(role),
                        None => item,
                    }
                }),
            )
            .child(
                Typeahead::new(
                    "berth",
                    "Berth",
                    berths.into_iter().flat_map(|(harbor, names)| {
                        names.map(|name| SearchableItem::new(name, name).group(harbor))
                    }),
                )
                .placeholder("Pick or search a berth")
                .has_entries_on_focus(true)
                .value(self.berth.clone())
                .on_change(cx.listener(|this, berth: &Option<_>, _, cx| {
                    this.berth.clone_from(berth);
                    cx.notify();
                }))
                .when(self.berth.is_none(), |field| {
                    field.status(InputStatus::warning("The ship has no berth yet."))
                }),
            )
            .child(
                Typeahead::new(
                    "home-port",
                    "Home port",
                    [SearchableItem::new("oslo", "Oslo")],
                )
                .size(ElementSize::Sm)
                .value(SearchableItem::new("oslo", "Oslo"))
                .disabled(true)
                .disabled_message("Set by the ship's papers"),
            )
            .into_any_element()
    }

    pub(super) fn power_searches(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let found: Vec<_> = VOYAGES
            .iter()
            .filter(|voyage| self.voyages.iter().all(|filter| voyage.matches(filter)))
            .collect();
        let crew = PowerSearchInput::Integer(PowerSearchNumbers {
            min: Some(0.0),
            units: Some("people".into()),
            ..Default::default()
        });
        let config = PowerSearchConfig::new([
            PowerSearchField::new(
                "ship",
                "Ship",
                [
                    PowerSearchOperator::new("contains", "contains", PowerSearchInput::string()),
                    PowerSearchOperator::new("is", "is", PowerSearchInput::string()),
                ],
            ),
            PowerSearchField::options(
                "status",
                "Status",
                [("port", "In port"), ("sea", "At sea"), ("late", "Late")],
            )
            .value_only_match(["is"]),
            PowerSearchField::new(
                "crew",
                "Crew",
                [
                    PowerSearchOperator::new("over", "is more than", crew.clone()),
                    PowerSearchOperator::new("under", "is less than", crew),
                ],
            ),
            PowerSearchField::boolean("cargo", "Carries cargo"),
        ])
        .content_search_field("ship");
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w(px(560.0))
            .max_w_full()
            .child(
                PowerSearch::new("voyages", config)
                    .label("Search voyages")
                    .placeholder("Ship, status, crew…")
                    .start_icon_named("search")
                    .filters(self.voyages.clone())
                    .result_count(found.len())
                    .on_change(cx.listener(|this, change: &PowerSearchChange, _, cx| {
                        this.voyages.clone_from(&change.filters);
                        cx.notify();
                    })),
            )
            .child(
                List::new("voyages-found").items(found.into_iter().map(|voyage| {
                    let status = match voyage.status {
                        "port" => "in port",
                        "sea" => "at sea",
                        _ => "late",
                    };
                    let cargo = if voyage.has_cargo { ", cargo" } else { "" };
                    ListItem::new(voyage.ship, voyage.ship)
                        .description(format!("{} people, {status}{cargo}", voyage.crew))
                })),
            )
            .into_any_element()
    }

    pub(super) fn tokenizers(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let people = [
            ("ada", "Ada Lovelace"),
            ("alan", "Alan Turing"),
            ("barbara", "Barbara Liskov"),
            ("grace", "Grace Hopper"),
            ("katherine", "Katherine Johnson"),
        ]
        .map(|(id, name)| SearchableItem::new(id, name));
        let boards = |field: Tokenizer, cx: &mut Context<'_, Self>| {
            field.value(self.boarding.clone()).on_change(cx.listener(
                |this, change: &TokenizerChange, _, cx| {
                    this.boarding.clone_from(&change.items);
                    cx.notify();
                },
            ))
        };
        let boarding = Tokenizer::new("boarding", "Boarding", people.clone())
            .description("Backspace takes the last one off.")
            .has_entries_on_focus(true)
            .has_clear(true);
        let one_line = Tokenizer::new("boarding-line", "On one line", people.clone())
            .token_overflow_behavior(TokenizerOverflowBehavior::UnfocusedInline);
        let grouped = Tokenizer::new("boarding-group", "Passengers", people);
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w(px(320.0))
            .child(boards(boarding, cx))
            .child(boards(one_line, cx))
            .child(
                Tokenizer::new(
                    "cargo",
                    "Cargo labels",
                    ["Fragile", "Keep dry", "Refrigerated"]
                        .map(|label| SearchableItem::new(label, label)),
                )
                .description("Type one of your own to create it.")
                .has_create(true)
                .max_entries(3)
                .end_content(
                    Text::new(format!("{} of 3", self.cargo.len())).role(TextRole::Supporting),
                )
                .value(self.cargo.clone())
                .on_change(cx.listener(|this, change: &TokenizerChange, _, cx| {
                    this.cargo.clone_from(&change.items);
                    cx.notify();
                })),
            )
            .child(
                InputGroup::new("boarding-row", "In a group")
                    .child(boards(grouped, cx))
                    .child(Button::new("boarding-send", "Notify")),
            )
            .into_any_element()
    }

    pub(super) fn palettes(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let commands = || {
            [
                SearchableItem::new("New file", "New file").group("File"),
                SearchableItem::new("Open file", "Open file").group("File"),
                SearchableItem::new("Go home", "Go home").group("Go to"),
                SearchableItem::new("Open settings", "Open settings")
                    .group("Go to")
                    .keywords(["preferences"]),
                SearchableItem::new("Change theme", "Change theme"),
            ]
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                row()
                    .items_center()
                    .child(
                        Button::new("open-palette", "Search commands")
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.palette_open = true;
                                cx.notify();
                            })),
                    )
                    .child(
                        Text::new(match &self.palette_ran {
                            None => "No command run yet.".to_owned(),
                            Some(command) => format!("Ran “{command}”."),
                        })
                        .color(TextColor::Secondary),
                    ),
            )
            .child(
                CommandPalette::new("palette", commands())
                    .open(self.palette_open)
                    .on_value_change(cx.listener(|this, command: &SharedString, _, cx| {
                        this.palette_ran = Some(command.clone());
                        cx.notify();
                    }))
                    .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                        this.palette_open = *open;
                        cx.notify();
                    })),
            )
            .child(
                CommandPalette::new("palette-preview", commands())
                    .open(true)
                    .inline(true)
                    .value("Open settings")
                    .width(px(420.0))
                    .render_item(|item, _, _, _| {
                        let keys = match item.id().as_ref() {
                            "New file" => Some("mod+n"),
                            "Open file" => Some("mod+o"),
                            _ => None,
                        };
                        div()
                            .flex()
                            .flex_1()
                            .items_center()
                            .justify_between()
                            .child(item.label().clone())
                            .children(keys.map(Kbd::new))
                    }),
            )
            .into_any_element()
    }
}
