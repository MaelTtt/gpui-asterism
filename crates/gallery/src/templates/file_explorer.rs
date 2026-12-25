//! Astryx's `file-explorer` page template, "File Explorer": folders opened
//! side by side in columns, and the details of the file picked last. The
//! texts are the template's own
//! (`packages/cli/assets/templates/pages/file-explorer` in Astryx's
//! repository).

use gpui_asterism::{prelude::FluentBuilder as _, *};

use super::{demo, icons};

/// How wide a column is, and the least the details take.
const COLUMN_WIDTH: Pixels = px(240.0);
const DETAILS_WIDTH: Pixels = px(320.0);

struct Item {
    name: &'static str,
    /// `None` for a file.
    children: Option<&'static [Item]>,
}

const fn file(name: &'static str) -> Item {
    Item {
        name,
        children: None,
    }
}

const fn folder(name: &'static str, children: &'static [Item]) -> Item {
    Item {
        name,
        children: Some(children),
    }
}

impl Item {
    /// What it holds, if there is something to open.
    fn opens(&self) -> Option<&'static [Self]> {
        self.children.filter(|children| !children.is_empty())
    }

    /// Its extension, or "File".
    fn kind(&self) -> String {
        match self.name.rfind('.') {
            Some(dot) if dot > 0 => self.name[dot + 1..].to_uppercase(),
            _ => "File".to_owned(),
        }
    }
}

static HOME: &[Item] = &[
    folder(
        "Applications",
        &[
            folder(
                "Chrome Apps",
                &[
                    file("Component Lab.app"),
                    file("Google Chat.app"),
                    file("Workchat.app"),
                ],
            ),
            file("Figma.app"),
            file("Safari.app"),
            file("Slack.app"),
            file("Terminal.app"),
            file("Visual Studio Code.app"),
            file("Xcode.app"),
        ],
    ),
    file("debug-storybook.log"),
    folder(
        "Desktop",
        &[
            file("Screenshot 2026-03-28.png"),
            file("meeting-notes.txt"),
            folder(
                "Projects",
                &[
                    file("README.md"),
                    folder("src", &[file("index.ts"), file("App.tsx")]),
                ],
            ),
        ],
    ),
    folder(
        "Documents",
        &[
            file("design-spec.pdf"),
            file("resume.docx"),
            folder(
                "Work",
                &[file("Q1-report.xlsx"), file("team-presentation.pptx")],
            ),
        ],
    ),
    folder(
        "Downloads",
        &[
            file("archive.zip"),
            file("installer.dmg"),
            file("photo-2026.jpg"),
        ],
    ),
    file("login-02-screenshot.png"),
    folder("Movies", &[file("screen-recording.mov")]),
    folder("Music", &[file("favorites.m3u")]),
    folder(
        "node_modules",
        &[
            folder("react", &[file("index.js")]),
            folder("react-dom", &[file("index.js")]),
        ],
    ),
    folder(
        "Pictures",
        &[
            folder(
                "vacation-2026",
                &[
                    file("IMG_0001.jpg"),
                    file("IMG_0002.jpg"),
                    file("IMG_0003.jpg"),
                ],
            ),
            folder(
                "Screenshots",
                &[file("Screen Shot 1.png"), file("Screen Shot 2.png")],
            ),
        ],
    ),
    folder("Public", &[folder("Drop Box", &[])]),
    folder(
        "astryx",
        &[
            file("README.md"),
            file("package.json"),
            folder(
                "packages",
                &[
                    folder(
                        "core",
                        &[folder(
                            "src",
                            &[file("Button.tsx"), file("Card.tsx"), file("Text.tsx")],
                        )],
                    ),
                    folder("cli", &[file("index.ts")]),
                ],
            ),
            folder(
                "apps",
                &[
                    folder("storybook", &[folder(".storybook", &[])]),
                    folder("sandbox", &[folder("src", &[])]),
                ],
            ),
        ],
    ),
];

pub(crate) struct FileExplorer {
    /// The place of what is picked in each column, from the first on.
    path: Vec<usize>,
    scroll: ScrollHandle,
}

impl FileExplorer {
    pub(crate) fn new() -> Self {
        Self {
            path: vec![0, 0, 0],
            scroll: ScrollHandle::new(),
        }
    }

    /// What is picked in each column.
    fn picked(&self) -> Vec<&'static Item> {
        let mut items = HOME;
        self.path
            .iter()
            .map_while(|&ix| {
                let item = items.get(ix)?;
                items = item.children.unwrap_or_default();
                Some(item)
            })
            .collect()
    }

    fn pick(&mut self, column: usize, ix: usize) {
        self.path.truncate(column);
        self.path.push(ix);
        // What opens beside it may be past the window's edge. An empty
        // folder opens nothing.
        let opens = self
            .picked()
            .last()
            .is_some_and(|item| item.children.is_none() || item.opens().is_some());
        if opens {
            self.scroll.scroll_to_item(column + 1);
        }
    }

    fn toolbar(&self, cx: &mut Context<'_, Self>) -> Toolbar {
        let tool = |id: &'static str, label: &'static str, icon| {
            IconButton::new(id, label, Icon::svg(icon).size(IconSize::Sm))
                .variant(ButtonVariant::Ghost)
                .size(ElementSize::Sm)
        };
        let act = |id, label, icon, message: &'static str| {
            tool(id, label, icon).on_click(move |_, _, cx| demo(message, cx))
        };
        let view = |value: &'static str, label: &'static str, icon| {
            SegmentedControlItem::new(value, label)
                .icon(Icon::svg(icon).size(IconSize::Sm))
                .label_hidden(true)
        };
        let folder = self
            .picked()
            .into_iter()
            .rfind(|item| item.children.is_some());
        Toolbar::new("toolbar", "File Explorer")
            .size(ElementSize::Sm)
            .dividers([SectionDivider::Bottom])
            .start(
                tool("back", "Go back", icons::CHEVRON_LEFT)
                    .disabled(self.path.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.path.pop();
                        cx.notify();
                    })),
            )
            .start(tool("forward", "Go forward", icons::CHEVRON_RIGHT).disabled(true))
            .start(Text::new(folder.map_or("Home", |item| item.name)).role(TextRole::Label))
            .center(
                SegmentedControl::new("view", "View mode")
                    .value("column")
                    .item(view("grid", "Grid", icons::GRID))
                    .item(view("list", "List", icons::ROWS))
                    .item(view("column", "Column", icons::COLUMNS))
                    .item(view("gallery", "Gallery", icons::TABLE))
                    .on_change(|view: &SharedString, _, cx| {
                        demo(format!("Demo: the {view} view would show here"), cx);
                    }),
            )
            .end(act(
                "group",
                "Group",
                icons::ADJUSTMENTS,
                "Demo: grouping options would open here",
            ))
            .end(act(
                "share",
                "Share",
                icons::SHARE,
                "Demo: sharing would start here",
            ))
            .end(act(
                "tags",
                "Tags",
                icons::TAG,
                "Demo: tags for the selection would open here",
            ))
            .end(act(
                "more",
                "More",
                icons::MORE,
                "Demo: more actions would open here",
            ))
            .end(act(
                "search",
                "Search",
                icons::SEARCH,
                "Demo: search in this folder would open here",
            ))
    }

    /// The items of a folder; `name` is the folder's.
    fn column(
        &self,
        column: usize,
        name: &'static str,
        items: &'static [Item],
        divider: bool,
        cx: &mut Context<'_, Self>,
    ) -> StackItem {
        let t = cx.tokens();
        let row = |(ix, item): (usize, &'static Item)| {
            let (icon, color) = match item.children {
                Some(_) => (icons::FOLDER, IconColor::Accent),
                None => (icons::FILE, IconColor::Secondary),
            };
            ListItem::new(ix, item.name)
                .start_content(Icon::svg(icon).size(IconSize::Sm).color(color))
                .when(item.opens().is_some(), |this| {
                    this.end_content(
                        Icon::svg(icons::CHEVRON_RIGHT)
                            .size(IconSize::Xsm)
                            .color(IconColor::Secondary),
                    )
                })
                .selected(self.path.get(column) == Some(&ix))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.pick(column, ix);
                    cx.notify();
                }))
        };
        StackItem::new()
            // Another folder opens at its top.
            .scrollable(SharedString::from(format!("{column} {name}")))
            .child(
                Section::new()
                    .w(COLUMN_WIDTH)
                    .min_h_full()
                    .padding(t.space.s2)
                    .variant(SectionVariant::Transparent)
                    .when(divider, |this| this.dividers([SectionDivider::End]))
                    .child(
                        List::new("items")
                            .density(ListDensity::Compact)
                            .items(items.iter().enumerate().map(row)),
                    ),
            )
    }

    fn details(file: &'static Item, cx: &App) -> StackItem {
        let kind = format!("{} Document", file.kind());
        let fact = |label: &'static str, value: SharedString| {
            MetadataListItem::new(label).child(Text::new(value))
        };
        StackItem::new()
            .size(StackItemSize::Fill)
            .flex_shrink_0()
            .flex_basis(DETAILS_WIDTH)
            .scrollable("details")
            .child(
                Section::new()
                    .padding(cx.tokens().space.s6)
                    .variant(SectionVariant::Transparent)
                    .child(
                        VStack::new()
                            .gap(SpacingStep::S4)
                            .h_align(StackAlign::Center)
                            .child(Avatar::new("file").name(file.name).size_px(96.0))
                            .child(
                                VStack::new()
                                    .gap(SpacingStep::S1)
                                    .h_align(StackAlign::Center)
                                    .child(Text::new(file.name).role(TextRole::Label))
                                    .child(Text::new(kind.clone()).role(TextRole::Supporting)),
                            )
                            .child(
                                MetadataList::new("information")
                                    .title("Information")
                                    .item(fact("Created", "March 28, 2026 at 2:15 PM".into()))
                                    .item(fact("Modified", "Yesterday, 10:27 PM".into()))
                                    .item(fact("Kind", kind.into())),
                            ),
                    ),
            )
    }
}

impl Render for FileExplorer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let picked = self.picked();
        let file = picked.last().filter(|item| item.children.is_none());
        let folders: Vec<_> = std::iter::once(("Home", HOME))
            .chain(
                picked
                    .iter()
                    .filter_map(|item| Some((item.name, item.opens()?))),
            )
            .collect();
        let last = folders.len() - 1;
        let columns = folders.into_iter().enumerate().map(|(ix, (name, items))| {
            let divider = ix < last || file.is_some();
            self.column(ix, name, items, divider, cx)
        });
        let columns = HStack::new()
            .h_full()
            .scrollable("columns")
            .scroll_handle(&self.scroll)
            .children(columns.collect::<Vec<_>>())
            .children(file.map(|file| Self::details(file, cx)));
        div()
            .size_full()
            .bg(cx.tokens().color.background_surface.hsla())
            .child(
                Layout::new()
                    .height(LayoutHeight::Fill)
                    .header(self.toolbar(cx))
                    .content(
                        LayoutContent::new()
                            .padding(0.0)
                            .scrollable(false)
                            .child(VisuallyHidden::new("Files").heading(1))
                            .child(columns),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picking_closes_the_columns_after_it() {
        let names = |page: &FileExplorer| page.picked().iter().map(|i| i.name).collect::<Vec<_>>();
        let mut page = FileExplorer::new();
        assert_eq!(
            names(&page),
            ["Applications", "Chrome Apps", "Component Lab.app"]
        );
        page.pick(1, 3);
        assert_eq!(names(&page), ["Applications", "Slack.app"]);
        page.pick(0, 1);
        assert_eq!(names(&page), ["debug-storybook.log"]);
        assert_eq!(page.picked()[0].kind(), "LOG");
    }
}
