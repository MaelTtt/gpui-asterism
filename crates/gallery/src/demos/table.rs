//! The table.

use gpui_asterism::*;

use crate::{Gallery, HOSTS, row};

impl Gallery {
    pub(super) fn tables(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let t = cx.tokens();
        let _file = |name: &'static str| {
            TreeListItem::new(name, name)
                .selected(self.open_file == name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_file = name.into();
                    cx.notify();
                }))
        };
        let (_name, _region, _status, _uptime) = HOSTS[self.drawer_host];
        let table_density = self.table_density;
        let table_sort = self.table_sort.clone();
        let table_selected = self.table_selected.clone();
        let selected_count = table_selected.len();
        let table_expanded = self.table_expanded.clone();
        let mut people = [
            (
                "ada",
                "Ada Lovelace",
                "Engineer",
                "Core",
                98_u32,
                TableRowStatus::Success,
                "Published the first algorithm intended for the Analytical Engine.",
            ),
            (
                "alan",
                "Alan Turing",
                "Researcher",
                "Foundations",
                94_u32,
                TableRowStatus::Info,
                "Formalized computation and the Entscheidungsproblem.",
            ),
            (
                "grace",
                "Grace Hopper",
                "Architect",
                "Compilers",
                91_u32,
                TableRowStatus::Accent,
                "Pioneered machine-independent programming languages and COBOL.",
            ),
            (
                "donald",
                "Donald Knuth",
                "Author",
                "Algorithms",
                89_u32,
                TableRowStatus::Warning,
                "Created TeX and The Art of Computer Programming.",
            ),
        ];
        for entry in table_sort.iter().rev() {
            let asc = entry.direction == TableSortDirection::Ascending;
            people.sort_by(|a, b| {
                let ord = match entry.sort_key.as_ref() {
                    "name" => a.1.cmp(b.1),
                    "role" => a.2.cmp(b.2),
                    "score" => a.4.cmp(&b.4),
                    _ => std::cmp::Ordering::Equal,
                };
                if asc { ord } else { ord.reverse() }
            });
        }
        let table_rows: Vec<TableRow> = people
            .iter()
            .map(|(key, name, role, _team, score, status, bio)| {
                let is_sel = table_selected.iter().any(|k| k == *key);
                let is_exp = table_expanded.iter().any(|k| k == *key);
                TableRow::new(*key)
                    .selected(is_sel)
                    .expanded(is_exp)
                    .status(*status)
                    .status_label(match status {
                        TableRowStatus::Success => "Verified",
                        TableRowStatus::Warning => "Needs review",
                        TableRowStatus::Info => "New",
                        _ => "Featured",
                    })
                    .label(*name)
                    .detail(Text::new(*bio).color(TextColor::Secondary))
                    .cells([
                        TableCell::text(*name),
                        TableCell::text(*role),
                        TableCell::text(format!("{score}")),
                    ])
            })
            .collect();
        let all_keys: Vec<SharedString> = people.iter().map(|p| SharedString::from(p.0)).collect();
        let column_settings = TableColumnSettings::new(
            [
                TableColumnOption::new("name", "Name").always_visible(true),
                TableColumnOption::new("role", "Role"),
                TableColumnOption::new("score", "Score"),
            ],
            self.table_columns.clone(),
        );
        let column_toggles = column_settings
            .options()
            .iter()
            .map(|option| {
                let key = option.key.clone();
                Checkbox::new(
                    SharedString::from(format!("tbl-col-{key}")),
                    option.label.clone(),
                )
                .size(ControlSize::Sm)
                .checked(column_settings.is_active(&key))
                .disabled(!column_settings.is_toggleable(&key))
                .on_change({
                    let next = column_settings.toggled(&key);
                    cx.listener(move |this, _, _, cx| {
                        this.table_columns = next.clone();
                        cx.notify();
                    })
                })
            })
            .collect::<Vec<_>>();
        let file =
            |key: &'static str, name: &'static str, kind: &'static str, size: &'static str| {
                TableRow::new(key).label(name).cells([
                    TableCell::text(name),
                    TableCell::text(kind),
                    TableCell::text(size),
                ])
            };
        let tree_table = Card::new().child(
            Table::new("gallery-table-tree")
                .density(TableDensity::Compact)
                .hover(true)
                .tree_row_click(true)
                .expanded_tree_rows(self.tree_expanded.clone())
                .on_toggle_tree_row(cx.listener(
                    |this, (key, open): &(SharedString, bool), _, cx| {
                        this.tree_expanded.retain(|k| k != key);
                        if *open {
                            this.tree_expanded.push(key.clone());
                        }
                        cx.notify();
                    },
                ))
                .on_expand_all_tree_rows(cx.listener(|this, next: &[SharedString], _, cx| {
                    this.tree_expanded = next.to_vec();
                    cx.notify();
                }))
                .columns([
                    TableColumn::new("name", "Name"),
                    TableColumn::new("kind", "Kind"),
                    TableColumn::new("size", "Size").align(TableColumnAlign::End),
                ])
                .rows([
                    file("src", "src", "Folder", "3 items").sub_rows([
                        file("components", "components", "Folder", "2 items").sub_rows([
                            file("button", "Button.rs", "Rust", "3 KB"),
                            file("table", "Table.rs", "Rust", "96 KB"),
                        ]),
                        file("lib", "lib.rs", "Rust", "2 KB"),
                    ]),
                    file("docs", "docs", "Folder", "1 item").sub_rows([file(
                        "readme",
                        "README.md",
                        "Markdown",
                        "4 KB",
                    )]),
                    file("cargo", "Cargo.toml", "TOML", "1 KB"),
                ]),
        );
        let events = [
            ("Deploy", "web", "2 min ago"),
            ("Build", "api", "8 min ago"),
            ("Review", "docs", "21 min ago"),
            ("Deploy", "api", "1 h ago"),
            ("Rollback", "web", "2 h ago"),
            ("Build", "web", "3 h ago"),
            ("Review", "api", "5 h ago"),
            ("Deploy", "docs", "1 day ago"),
            ("Build", "docs", "2 days ago"),
        ];
        let load_more_table = Card::new().child(
            Table::new("gallery-table-load-more")
                .density(TableDensity::Compact)
                .columns([
                    TableColumn::new("event", "Event"),
                    TableColumn::new("service", "Service"),
                    TableColumn::new("when", "When").align(TableColumnAlign::End),
                ])
                .rows(events.iter().take(self.load_shown).enumerate().map(
                    |(i, (event, service, when))| {
                        TableRow::new(SharedString::from(format!("event-{i}"))).cells([
                            TableCell::text(*event),
                            TableCell::text(*service),
                            TableCell::text(*when),
                        ])
                    },
                ))
                .has_more(self.load_shown < events.len())
                .loading_more(self.load_busy)
                .on_load_more(cx.listener(|this, _, window, cx| {
                    // A stand-in for a request: the next batch arrives later.
                    this.load_busy = true;
                    cx.notify();
                    cx.spawn_in(window, async move |this, cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(700))
                            .await;
                        let _ = this.update(cx, |this, cx| {
                            this.load_shown += 3;
                            this.load_busy = false;
                            cx.notify();
                        });
                    })
                    .detach();
                })),
        );
        let paged_table = Card::new().child(
            Table::new("gallery-table-paged")
                .density(TableDensity::Compact)
                .columns([
                    TableColumn::new("event", "Event"),
                    TableColumn::new("service", "Service"),
                    TableColumn::new("when", "When").align(TableColumnAlign::End),
                ])
                .rows(
                    paginate(&events, self.events_page, 3)
                        .iter()
                        .enumerate()
                        .map(|(i, (event, service, when))| {
                            let key = (self.events_page - 1) * 3 + i;
                            TableRow::new(SharedString::from(format!("event-{key}"))).cells([
                                TableCell::text(*event),
                                TableCell::text(*service),
                                TableCell::text(*when),
                            ])
                        }),
                )
                .row_index_start((self.events_page - 1) * 3 + 1)
                .row_count(events.len() + 1)
                .pagination(
                    TablePagination::new(self.events_page)
                        .total_items(events.len())
                        .page_size(3)
                        .variant(TablePaginationVariant::Count)
                        .align(TablePaginationAlign::End)
                        .on_change(cx.listener(|this, page: &usize, _, cx| {
                            this.events_page = *page;
                            cx.notify();
                        })),
                ),
        );
        let resize_table = Card::new().child(
            Table::new("gallery-table-resize")
                .density(TableDensity::Compact)
                .dividers(TableDividers::Grid)
                .columns([
                    TableColumn::new("service", "Service")
                        .width(ColumnWidth::proportional_min(1.0, 100.0)),
                    TableColumn::new("owner", "Owner"),
                    TableColumn::new("region", "Region").resizable(false),
                    TableColumn::new("uptime", "Uptime").align(TableColumnAlign::End),
                ])
                .rows(
                    [
                        ("web", "Frontend", "iad", "99.98%"),
                        ("api", "Platform", "sjc", "99.95%"),
                        ("docs", "Developer relations", "fra", "99.99%"),
                    ]
                    .map(|(service, owner, region, uptime)| {
                        TableRow::new(service).cells([service, owner, region, uptime])
                    }),
                )
                .column_widths(self.column_widths.clone())
                .on_column_resize_end(cx.listener(
                    |this, updates: &[(SharedString, f32)], _, cx| {
                        for (key, width) in updates {
                            match this.column_widths.iter_mut().find(|(k, _)| k == key) {
                                Some(entry) => entry.1 = *width,
                                None => this.column_widths.push((key.clone(), *width)),
                            }
                        }
                        cx.notify();
                    },
                )),
        );
        let sticky_table = div().max_w(px(420.0)).child(
            Card::new().child(
                Table::new("gallery-table-sticky")
                    .striped(true)
                    .hover(true)
                    .columns([
                        TableColumn::new("host", "Host").width(ColumnWidth::pixel(120.0)),
                        TableColumn::new("cpu", "CPU").width(ColumnWidth::pixel(110.0)),
                        TableColumn::new("memory", "Memory").width(ColumnWidth::pixel(110.0)),
                        TableColumn::new("disk", "Disk").width(ColumnWidth::pixel(110.0)),
                        TableColumn::new("status", "Status").width(ColumnWidth::pixel(100.0)),
                    ])
                    .rows(
                        [
                            ("web-1", "42%", "6.1 GB", "120 GB", "Healthy"),
                            ("web-2", "77%", "7.4 GB", "98 GB", "Busy"),
                            ("db-1", "31%", "28 GB", "1.2 TB", "Healthy"),
                        ]
                        .map(|(host, cpu, memory, disk, status)| {
                            TableRow::new(host).cells([host, cpu, memory, disk, status])
                        }),
                    )
                    .sticky_start_columns(["host"])
                    .sticky_end_columns(["status"]),
            ),
        );
        let crew = [
            ("ada", "Ada Lovelace", "Engineer", 98_u32, "Core"),
            ("alan", "Alan Turing", "Researcher", 94, "Research"),
            ("grace", "Grace Hopper", "Architect", 91, "Core"),
            ("edsger", "Edsger Dijkstra", "Researcher", 90, "Research"),
            ("barbara", "Barbara Liskov", "Engineer", 93, "Core"),
        ];
        // Ten thousand rows, of which only those in view are built.
        let orders_table = Card::new().child(
            ScrollableArea::new("table-orders-scroll", "Orders")
                .height(px(240.0))
                .child(
                    Table::new("gallery-table-orders")
                        .accessibility_label("Ten thousand orders")
                        .striped(true)
                        .hover(true)
                        .columns([
                            TableColumn::new("order", "Order"),
                            TableColumn::new("status", "Status"),
                            TableColumn::new("total", "Total").align(TableColumnAlign::End),
                        ])
                        .virtual_rows(10_000, |index, _, _| {
                            TableRow::new(index.to_string()).cells([
                                format!("Order {}", index + 1),
                                "Ready to ship".to_owned(),
                                format!("${}", index * 37 % 1000),
                            ])
                        }),
                ),
        );
        let grouped_table = div()
            .flex()
            .flex_col()
            .gap(px(t.space.s2))
            .child(row().children(column_toggles))
            .child(
                Card::new().child(
                    Table::new("gallery-table-grouped")
                        .active_columns(column_settings.active_keys().to_vec())
                        .collapsed_groups(self.table_collapsed.clone())
                        .on_toggle_group(cx.listener(|this, group: &SharedString, _, cx| {
                            if let Some(i) = this.table_collapsed.iter().position(|g| g == group) {
                                this.table_collapsed.remove(i);
                            } else {
                                this.table_collapsed.push(group.clone());
                            }
                            cx.notify();
                        }))
                        .columns([
                            TableColumn::new("name", "Name"),
                            TableColumn::new("role", "Role"),
                            TableColumn::new("score", "Score").align(TableColumnAlign::End),
                        ])
                        .rows(crew.iter().map(|(key, name, role, score, team)| {
                            TableRow::new(*key).group(*team).cells([
                                TableCell::text(*name),
                                TableCell::text(*role),
                                TableCell::text(format!("{score}")),
                            ])
                        })),
                ),
            );
        let orders = [
            ("o1", "Ada Lovelace", 1500.0, "paid", "Paid"),
            ("o2", "Alan Turing", 320.0, "pending", "Pending"),
            ("o3", "Grace Hopper", 2750.0, "paid", "Paid"),
            ("o4", "Edsger Dijkstra", 90.0, "refunded", "Refunded"),
        ];
        let filter_of = |key: &str| {
            self.table_filters
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
        };
        let (name_filter, amount_filter, status_filter) =
            (filter_of("name"), filter_of("amount"), filter_of("status"));
        let filtered_table = div()
            .flex()
            .flex_col()
            .gap(px(t.space.s2))
            .child(
                row().child(
                    SegmentedControl::new("tbl-filter-variant", "Filter placement")
                        .size(ElementSize::Sm)
                        .value(match self.filter_variant {
                            TableFilterVariant::Popover => "popover",
                            TableFilterVariant::Inline => "inline",
                            TableFilterVariant::InlineCompact => "inline-compact",
                        })
                        .item(SegmentedControlItem::new("popover", "Popover"))
                        .item(SegmentedControlItem::new("inline", "Inline"))
                        .item(SegmentedControlItem::new(
                            "inline-compact",
                            "Inline compact",
                        ))
                        .on_change(cx.listener(|this, v: &SharedString, _, cx| {
                            this.filter_variant = match v.as_ref() {
                                "inline" => TableFilterVariant::Inline,
                                "inline-compact" => TableFilterVariant::InlineCompact,
                                _ => TableFilterVariant::Popover,
                            };
                            cx.notify();
                        })),
                ),
            )
            .child(
                Card::new().child(
                    Table::new("gallery-table-filtered")
                        .filter_variant(self.filter_variant)
                        .filters(self.table_filters.clone())
                        .on_filter_change(cx.listener(
                            |this,
                             (key, next): &(SharedString, Option<TableFilterValue>),
                             _,
                             cx| {
                                this.table_filters.retain(|(k, _)| k != key);
                                if let Some(next) = next {
                                    this.table_filters.push((key.clone(), next.clone()));
                                }
                                cx.notify();
                            },
                        ))
                        .columns([
                            TableColumn::new("name", "Customer").filter(TableFilter::text()),
                            TableColumn::new("amount", "Min amount")
                                .align(TableColumnAlign::End)
                                .filter(TableFilter::integer().min(0.0)),
                            TableColumn::new("status", "Status").filter(TableFilter::choices([
                                ("paid", "Paid"),
                                ("pending", "Pending"),
                                ("refunded", "Refunded"),
                            ])),
                        ])
                        .rows(
                            orders
                                .iter()
                                .filter(|(_, name, amount, status, _)| {
                                    let name_ok = match &name_filter {
                                        Some(TableFilterValue::Text(s)) => {
                                            name.to_lowercase().contains(&s.to_lowercase())
                                        }
                                        _ => true,
                                    };
                                    let amount_ok = match &amount_filter {
                                        Some(TableFilterValue::Number(min)) => amount >= min,
                                        _ => true,
                                    };
                                    let status_ok = match &status_filter {
                                        Some(TableFilterValue::Choices(chosen)) => {
                                            chosen.iter().any(|s| s.as_ref() == *status)
                                        }
                                        _ => true,
                                    };
                                    name_ok && amount_ok && status_ok
                                })
                                .map(|(key, name, amount, _, label)| {
                                    TableRow::new(*key).cells([
                                        TableCell::text(*name),
                                        TableCell::text(format!("{amount:.0}")),
                                        TableCell::text(*label),
                                    ])
                                }),
                        ),
                ),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(t.space.s4))
            .w_full()
            .child(
                row().child(
                    SegmentedControl::new("tbl-density", "Table density")
                        .size(ElementSize::Sm)
                        .value(match table_density {
                            TableDensity::Compact => "compact",
                            TableDensity::Balanced => "balanced",
                            TableDensity::Spacious => "spacious",
                        })
                        .item(SegmentedControlItem::new("compact", "Compact"))
                        .item(SegmentedControlItem::new("balanced", "Balanced"))
                        .item(SegmentedControlItem::new("spacious", "Spacious"))
                        .on_change(cx.listener(|this, v: &SharedString, _, cx| {
                            this.table_density = match v.as_ref() {
                                "compact" => TableDensity::Compact,
                                "spacious" => TableDensity::Spacious,
                                _ => TableDensity::Balanced,
                            };
                            cx.notify();
                        })),
                ),
            )
            .child(
                Card::new()
                    .child(
                        TableSelectionToolbar::new("gallery-bulk", selected_count)
                            .dividers([SectionDivider::Bottom])
                            .start(
                                Button::new("bulk-archive", "Archive")
                                    .variant(ButtonVariant::Ghost),
                            )
                            .start(
                                Button::new("bulk-export", "Export").variant(ButtonVariant::Ghost),
                            )
                            .on_clear(cx.listener(|this, _, _, cx| {
                                this.table_selected.clear();
                                cx.notify();
                            })),
                    )
                    .child(
                        Table::new("gallery-table")
                            .density(table_density)
                            .striped(true)
                            .hover(true)
                            .selectable(true)
                            .expandable(true)
                            .multi_sort(true)
                            .sort(table_sort)
                            .on_sort_change(cx.listener(|this, next: &[TableSortEntry], _, cx| {
                                this.table_sort = next.to_vec();
                                cx.notify();
                            }))
                            .on_select_row(cx.listener(
                                |this, (key, next): &(SharedString, bool), _, cx| {
                                    if *next {
                                        if !this.table_selected.contains(key) {
                                            this.table_selected.push(key.clone());
                                        }
                                    } else {
                                        this.table_selected.retain(|k| k != key);
                                    }
                                    cx.notify();
                                },
                            ))
                            .on_select_all(cx.listener(move |this, next_all: &bool, _, cx| {
                                if *next_all {
                                    this.table_selected = all_keys.clone();
                                } else {
                                    this.table_selected.clear();
                                }
                                cx.notify();
                            }))
                            .animated_layout(true)
                            .on_toggle_expand(cx.listener(
                                |this, (key, next): &(SharedString, bool), _, cx| {
                                    if *next {
                                        if !this.table_expanded.contains(key) {
                                            this.table_expanded.push(key.clone());
                                        }
                                    } else {
                                        this.table_expanded.retain(|k| k != key);
                                    }
                                    cx.notify();
                                },
                            ))
                            .columns([
                                TableColumn::new("name", "Name")
                                    .width(ColumnWidth::proportional_min(2.0, 140.0))
                                    .sortable(true),
                                TableColumn::new("role", "Role")
                                    .width(ColumnWidth::proportional_min(1.0, 100.0))
                                    .sortable(true),
                                TableColumn::new("score", "Score")
                                    .width(ColumnWidth::pixel(96.0))
                                    .align(TableColumnAlign::End)
                                    .sortable(true),
                            ])
                            .rows(table_rows),
                    ),
            )
            .child(grouped_table)
            .child(tree_table)
            .child(load_more_table)
            .child(paged_table)
            .child(resize_table)
            .child(sticky_table)
            .child(filtered_table)
            .child(orders_table)
            .child(
                Table::new("gallery-table-children")
                    .density(TableDensity::Compact)
                    .dividers(TableDividers::Grid)
                    .header(
                        TableHeader::new().row(TableRow::new("h").header_row(true).cells([
                            TableHeaderCell::text("Quarter"),
                            TableHeaderCell::text("Revenue"),
                            TableHeaderCell::text("Net"),
                        ])),
                    )
                    .body(TableBody::new().rows([
                        TableRow::new("q1").cells([
                            TableCell::text("Q1"),
                            TableCell::text("$120k"),
                            TableCell::text("$40k"),
                        ]),
                        TableRow::new("q2").cells([
                            TableCell::text("Q2"),
                            TableCell::text("$145k"),
                            TableCell::text("$57k"),
                        ]),
                    ]))
                    .footer(TableFooter::new().row(TableRow::new("tot").cells([
                        TableCell::text("Total"),
                        TableCell::text("$265k"),
                        TableCell::text("$97k"),
                    ]))),
            )
            .into_any_element()
    }
}
