//! Astryx's `kanban-board` page template, "Kanban Board": a sprint's tasks as
//! cards, dragged between columns or moved from their menu. The texts are the
//! template's own (`packages/cli/assets/templates/pages/kanban-board` in
//! Astryx's repository).

use std::collections::HashMap;

use gpui_asterism::{prelude::FluentBuilder as _, *};

use super::{demo, icons};

/// The width under which the columns stack (`SIDE_BY_SIDE` in the template).
const SIDE_BY_SIDE: Pixels = px(768.0);

/// How wide a column is beside the others (`COLUMN_WIDTH`).
const COLUMN_WIDTH: Pixels = px(300.0);

struct Column {
    title: &'static str,
    status: StatusDotVariant,
    tooltip: &'static str,
    empty: (&'static str, &'static str, &'static [u8]),
}

const COLUMNS: [Column; 4] = [
    Column {
        title: "To-do",
        status: StatusDotVariant::Neutral,
        tooltip: "Items assigned to this sprint, waiting to be picked up.",
        empty: (
            "To-do is empty",
            "Items pulled into this sprint appear here.",
            icons::INBOX,
        ),
    },
    Column {
        title: "In progress",
        status: StatusDotVariant::Accent,
        tooltip: "Items currently in progress.",
        empty: (
            "Nothing in progress",
            "Items being worked on appear here.",
            icons::REFRESH,
        ),
    },
    Column {
        title: "In review",
        status: StatusDotVariant::Warning,
        tooltip: "Items waiting for your review.",
        empty: (
            "Nothing in review",
            "Items awaiting your review appear here.",
            icons::CHECKLIST,
        ),
    },
    Column {
        title: "Done",
        status: StatusDotVariant::Success,
        tooltip: "Items that have been handled.",
        empty: (
            "Nothing done yet",
            "Completed items appear here.",
            icons::SUCCESS,
        ),
    },
];

const LOW: (&str, BadgeVariant) = ("Low", BadgeVariant::Teal);
const MEDIUM: (&str, BadgeVariant) = ("Medium", BadgeVariant::Warning);
const HIGH: (&str, BadgeVariant) = ("High", BadgeVariant::Error);

#[derive(Clone, Copy)]
struct Task {
    /// Its place in [`COLUMNS`].
    column: usize,
    name: &'static str,
    priority: (&'static str, BadgeVariant),
    title: &'static str,
    description: &'static str,
    dates: &'static str,
}

const TASKS: [Task; 7] = [
    Task {
        column: 0,
        name: "Task 4821",
        priority: LOW,
        title: "Draft project kickoff brief",
        description: "Write a short brief outlining goals, scope, and success criteria for the \
                      upcoming project.",
        dates: "Edited 2h ago · Due Jul 8",
    },
    Task {
        column: 0,
        name: "Task 4842",
        priority: LOW,
        title: "Collect feedback from stakeholders",
        description: "Gather input from key stakeholders and summarize the main themes for the \
                      next review.",
        dates: "Edited 1d ago · Due Jul 11",
    },
    Task {
        column: 1,
        name: "Task 4825",
        priority: HIGH,
        title: "Design the landing page layout",
        description: "Create a first-pass layout for the landing page and share it for early \
                      feedback.",
        dates: "Edited 18m ago · Due Jul 3",
    },
    Task {
        column: 1,
        name: "Task 4833",
        priority: MEDIUM,
        title: "Set up the project workspace",
        description: "Configure the shared workspace and invite the team so everyone has access.",
        dates: "Edited 5m ago · Due Jul 4",
    },
    Task {
        column: 3,
        name: "Task 4788",
        priority: LOW,
        title: "Write the weekly status update",
        description: "Summarize progress, blockers, and next steps in a short update for the team.",
        dates: "Edited Yesterday · Due Jul 1",
    },
    Task {
        column: 3,
        name: "Task 4789",
        priority: HIGH,
        title: "Prepare the demo walkthrough",
        description: "Put together a short walkthrough covering the main features for the demo.",
        dates: "Edited 3d ago · Due Jun 30",
    },
    Task {
        column: 3,
        name: "Task 4790",
        priority: MEDIUM,
        title: "Review and merge open changes",
        description: "Go through the pending changes, leave comments, and merge the ones that are \
                      ready.",
        dates: "Edited 4d ago · Due Jun 28",
    },
];

/// Where a carried card would land: a column, and a place among its other
/// cards.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Slot {
    column: usize,
    index: usize,
}

/// The card being carried, by its task's name.
#[derive(Clone, Copy)]
struct Carried {
    name: &'static str,
    /// The room it leaves where it would land.
    height: Pixels,
    slot: Option<Slot>,
}

/// What GPUI carries during a drag.
struct CardDrag;

pub(crate) struct KanbanBoard {
    /// Those of a column keep their order.
    tasks: Vec<Task>,
    sprint: SharedString,
    carried: Option<Carried>,
    /// Where each column's cards go, and each card, as last drawn.
    column_bounds: [Bounds<Pixels>; COLUMNS.len()],
    card_bounds: HashMap<&'static str, Bounds<Pixels>>,
}

impl KanbanBoard {
    pub(crate) fn new() -> Self {
        Self {
            tasks: TASKS.to_vec(),
            sprint: "003".into(),
            carried: None,
            column_bounds: Default::default(),
            card_bounds: HashMap::new(),
        }
    }

    /// The tasks of a column, without the one being carried.
    fn resting(&self, column: usize) -> impl Iterator<Item = &Task> {
        let carried = self.carried.map(|carried| carried.name);
        self.tasks
            .iter()
            .filter(move |task| task.column == column && Some(task.name) != carried)
    }

    fn slot_at(&self, at: Point<Pixels>) -> Option<Slot> {
        let column = self
            .column_bounds
            .iter()
            .position(|bounds| bounds.contains(&at))?;
        let index = self
            .resting(column)
            .take_while(|task| {
                self.card_bounds
                    .get(task.name)
                    .is_some_and(|bounds| at.y >= bounds.center().y)
            })
            .count();
        Some(Slot { column, index })
    }

    /// Puts the carried card down where it would land.
    fn put_down(&mut self) {
        let landing = self.carried.and_then(|carried| {
            let slot = carried.slot?;
            let before = self.resting(slot.column).nth(slot.index).map(|t| t.name);
            Some((carried.name, slot.column, before))
        });
        self.carried = None;
        let Some((name, column, before)) = landing else {
            return;
        };
        let Some(from) = self.tasks.iter().position(|task| task.name == name) else {
            return;
        };
        let task = Task {
            column,
            ..self.tasks.remove(from)
        };
        let to = before
            .and_then(|before| self.tasks.iter().position(|task| task.name == before))
            .unwrap_or(self.tasks.len());
        self.tasks.insert(to, task);
    }

    fn header(&self, cx: &mut Context<'_, Self>) -> LayoutHeader {
        let t = cx.tokens();
        let tool = |id: &'static str, label: &'static str, icon, message: &'static str| {
            IconButton::new(id, label, Icon::svg(icon).size(IconSize::Sm))
                .on_click(move |_, _, cx| demo(message, cx))
        };
        let sprints = [
            ("003", "Sprint 003"),
            ("002", "Sprint 002"),
            ("001", "Sprint 001"),
        ];
        LayoutHeader::new()
            .has_divider(true)
            .padding(SpacingStep::S4)
            .child(
                Toolbar::new("actions", "Board actions")
                    .gap(SpacingStep::S2)
                    .start(Heading::new(3, "Sprint Board").accessibility_level(1))
                    .start(Badge::new(self.tasks.len().to_string()))
                    .end(
                        HStack::new()
                            .gap(SpacingStep::S2)
                            .wrap(StackWrap::Wrap)
                            .child(
                                Selector::new("sprint", "Sprint")
                                    .label_hidden(true)
                                    .width(px(200.0))
                                    .options(
                                        sprints.map(|(id, name)| SelectorOption::new(id, name)),
                                    )
                                    .value(self.sprint.clone())
                                    .on_change(cx.listener(
                                        |this, sprint: &SharedString, _, cx| {
                                            this.sprint = sprint.clone();
                                            cx.notify();
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .my(px(t.space.s1))
                                    .child(Divider::vertical().variant(DividerVariant::Strong)),
                            )
                            .child(
                                HStack::new()
                                    .gap(SpacingStep::S1)
                                    .v_align(StackAlign::Center)
                                    .child(tool(
                                        "sort",
                                        "Sort",
                                        icons::ARROWS_UP_DOWN,
                                        "Demo: sort options would open here",
                                    ))
                                    .child(tool(
                                        "filter",
                                        "Filter",
                                        icons::FUNNEL,
                                        "Demo: filters would open here",
                                    ))
                                    .child(tool(
                                        "search",
                                        "Search",
                                        icons::SEARCH,
                                        "Demo: search across the board would open here",
                                    )),
                            )
                            .child(
                                Button::new("add", "Add task")
                                    .variant(ButtonVariant::Primary)
                                    .icon(Icon::svg(icons::ADD).size(IconSize::Sm))
                                    .on_click(|_, _, cx| {
                                        demo("Demo: a new task form would open here", cx);
                                    }),
                            ),
                    ),
            )
    }

    /// A card in its column, which can be picked up.
    fn card(&self, task: Task, cx: &mut Context<'_, Self>) -> impl IntoElement + use<> {
        let t = cx.tokens();
        let page = cx.entity();
        let watched = page.clone();
        let menu = MoreMenu::new("actions")
            .label("Work item actions")
            .size(ElementSize::Sm)
            .child(DropdownMenuItem::new("Open").on_click(move |_, _, cx| {
                demo(format!("Demo: {} would open here", task.name), cx);
            }))
            .child(
                DropdownMenuItem::new("Assign to me").on_click(move |_, _, cx| {
                    let name = task.name;
                    demo(format!("Demo: {name} would be assigned to you here"), cx);
                }),
            )
            .child(DropdownMenuDivider::new())
            .children(
                COLUMNS
                    .iter()
                    .enumerate()
                    .filter(|(ix, _)| *ix != task.column)
                    .map(|(ix, column)| {
                        let page = page.clone();
                        DropdownMenuItem::new(format!("Move to {}", column.title)).on_click(
                            move |_, _, cx| {
                                page.update(cx, |page, cx| {
                                    for moved in &mut page.tasks {
                                        if moved.name == task.name {
                                            moved.column = ix;
                                        }
                                    }
                                    cx.notify();
                                });
                            },
                        )
                    }),
            );
        div()
            .id(task.name)
            .relative()
            .rounded(px(t.radius.container))
            .cursor_grab()
            .hover(|style| style.shadow(shadows(t.shadow.med)))
            .child(
                Card::new()
                    .padding(SpacingStep::S3)
                    .child(contents(task, menu)),
            )
            .child(
                canvas(
                    move |bounds, _, cx| {
                        watched.update(cx, |page, _| {
                            page.card_bounds.insert(task.name, bounds);
                        });
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .on_drag(CardDrag, move |_, _, _, cx| {
                let size = page.update(cx, |page, cx| {
                    let size = page.card_bounds.get(task.name).map(|bounds| bounds.size);
                    let size = size.unwrap_or_default();
                    page.carried = Some(Carried {
                        name: task.name,
                        height: size.height,
                        slot: None,
                    });
                    cx.notify();
                    size
                });
                cx.new(|_| Floating {
                    task,
                    width: size.width,
                })
            })
    }

    fn column(&self, ix: usize, narrow: bool, cx: &mut Context<'_, Self>) -> Card {
        let t = cx.tokens();
        let column = &COLUMNS[ix];
        let count = self.tasks.iter().filter(|task| task.column == ix).count();
        let landing = self
            .carried
            .and_then(|carried| carried.slot.map(|slot| (slot, carried.height)))
            .filter(|(slot, _)| slot.column == ix);
        let resting: Vec<Task> = self.resting(ix).copied().collect();
        let mut cards: Vec<AnyElement> = resting
            .iter()
            .map(|task| self.card(*task, cx).into_any_element())
            .collect();
        if let Some((slot, height)) = landing {
            let room = div()
                .h(height)
                .rounded(px(t.radius.container))
                .bg(t.color.background_muted.hsla());
            cards.insert(slot.index.min(cards.len()), room.into_any_element());
        }
        let page = cx.entity();
        let header = HStack::new()
            .h_align(StackAlign::Between)
            .v_align(StackAlign::Center)
            .child(
                HStack::new()
                    .gap(SpacingStep::S2)
                    .v_align(StackAlign::Center)
                    .child(StatusDot::new(
                        format!("status-{}", column.title),
                        column.status,
                        format!("{} status", column.title),
                    ))
                    .child(Heading::new(4, column.title).accessibility_level(2))
                    .child(
                        InfoTip::new(format!("about-{}", column.title), column.tooltip)
                            .label(format!("About {}", column.title)),
                    ),
            )
            .child(
                Text::new(count.to_string())
                    .role(TextRole::Supporting)
                    .color(TextColor::Secondary)
                    .tabular_numbers(true),
            );
        let (title, description, icon) = column.empty;
        Card::new()
            .variant(CardVariant::Muted)
            .padding(SpacingStep::S0)
            .flex_none()
            .map(|this| {
                if narrow {
                    this.w_full()
                } else {
                    this.w(COLUMN_WIDTH).h_full()
                }
            })
            .child(
                Layout::new()
                    .height(if narrow {
                        LayoutHeight::Auto
                    } else {
                        LayoutHeight::Fill
                    })
                    .header(
                        LayoutHeader::new()
                            .has_divider(true)
                            .padding(SpacingStep::S3)
                            .child(header),
                    )
                    .content(
                        LayoutContent::new()
                            .id(column.title)
                            .padding(SpacingStep::S2)
                            .child(
                                canvas(
                                    move |bounds, _, cx| {
                                        page.update(cx, |page, _| page.column_bounds[ix] = bounds);
                                    },
                                    |_, (), _, _| {},
                                )
                                .absolute()
                                .inset_0(),
                            )
                            .when(cards.is_empty(), |this| {
                                this.child(
                                    EmptyState::new(title)
                                        .description(description)
                                        .compact(true)
                                        .icon(
                                            Icon::svg(icon)
                                                .size(IconSize::Lg)
                                                .color(IconColor::Secondary),
                                        )
                                        .py(px(t.space.s10)),
                                )
                            })
                            .child(VStack::new().gap(SpacingStep::S2).children(cards)),
                    ),
            )
    }

    fn board(&self, narrow: bool, cx: &mut Context<'_, Self>) -> Stack {
        let columns = (0..COLUMNS.len()).map(|ix| self.column(ix, narrow, cx));
        Stack::new()
            .direction(if narrow {
                Axis::Vertical
            } else {
                Axis::Horizontal
            })
            .gap(SpacingStep::S4)
            .padding(SpacingStep::S4)
            .size_full()
            .scrollable("board")
            .children(columns.collect::<Vec<_>>())
    }
}

impl Render for KanbanBoard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        if !cx.has_active_drag() {
            // Let go outside the board, it goes back to where it was.
            self.carried = None;
        }
        let page = cx.entity();
        let board = container_query(move |size, _, cx| {
            page.update(cx, |page, cx| page.board(size.width < SIDE_BY_SIDE, cx))
        });
        div()
            .id("kanban-board")
            .size_full()
            .bg(cx.tokens().color.background_surface.hsla())
            .on_drag_move(cx.listener(|this, drag: &DragMoveEvent<CardDrag>, _, cx| {
                let slot = this.slot_at(drag.event.position);
                if let Some(carried) = &mut this.carried
                    && carried.slot != slot
                {
                    carried.slot = slot;
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|this, _: &CardDrag, _, cx| {
                this.put_down();
                cx.notify();
            }))
            .child(
                Layout::new()
                    .height(LayoutHeight::Fill)
                    .header(self.header(cx))
                    .content(LayoutContent::new().padding(SpacingStep::S0).child(board)),
            )
    }
}

/// The carried card, which follows the pointer.
struct Floating {
    task: Task,
    width: Pixels,
}

impl Render for Floating {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        let menu = MoreMenu::new("actions")
            .label("Work item actions")
            .size(ElementSize::Sm);
        Card::new()
            .padding(SpacingStep::S3)
            .elevation(Elevation::High)
            .w(self.width)
            .child(contents(self.task, menu))
    }
}

/// What a card holds, in its column and while it is carried.
fn contents(task: Task, menu: MoreMenu) -> Stack {
    let secondary = |text: &'static str| {
        Text::new(text)
            .role(TextRole::Supporting)
            .color(TextColor::Secondary)
    };
    let (priority, color) = task.priority;
    VStack::new()
        .gap(SpacingStep::S2)
        .child(
            HStack::new()
                .h_align(StackAlign::Between)
                .v_align(StackAlign::Start)
                .child(
                    HStack::new()
                        .gap(SpacingStep::S1)
                        .v_align(StackAlign::Center)
                        .wrap(StackWrap::Wrap)
                        .child(Badge::new(task.name))
                        .child(Badge::new(priority).variant(color)),
                )
                .child(menu),
        )
        .child(
            VStack::new()
                .gap(SpacingStep::S1)
                .child(Heading::new(4, task.title).accessibility_level(3))
                .child(secondary(task.description).max_lines(2)),
        )
        .child(secondary(task.dates))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names' last digits, column by column.
    fn board(page: &KanbanBoard) -> Vec<Vec<&str>> {
        (0..COLUMNS.len())
            .map(|ix| page.resting(ix).map(|task| &task.name[7..]).collect())
            .collect()
    }

    fn drop_at(page: &mut KanbanBoard, name: &'static str, column: usize, index: usize) {
        page.carried = Some(Carried {
            name,
            height: px(150.0),
            slot: Some(Slot { column, index }),
        });
        page.put_down();
    }

    #[test]
    fn a_card_lands_where_it_is_let_go() {
        let mut page = KanbanBoard::new();
        drop_at(&mut page, "Task 4821", 3, 1);
        let done = vec!["88", "21", "89", "90"];
        assert_eq!(board(&page), [vec!["42"], vec!["25", "33"], vec![], done]);
        drop_at(&mut page, "Task 4788", 3, 3);
        assert_eq!(
            board(&page)[3],
            ["21", "89", "90", "88"],
            "in its own column"
        );
        drop_at(&mut page, "Task 4825", 2, 0);
        assert_eq!(board(&page)[2], ["25"], "in an empty one");
    }
}
