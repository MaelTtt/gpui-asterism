//! Lists and trees.

use gpui_asterism::*;

use crate::Gallery;

impl Gallery {
    pub(super) fn lists(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let selected_list = self.list_selected.clone();
        let nav_item = |id: &'static str, label: &'static str| {
            ListItem::new(id, label)
                .selected(selected_list == id)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.list_selected = id.into();
                    cx.notify();
                }))
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                List::new("list-nav").items([
                    nav_item("inbox", "Inbox")
                        .end_content(Badge::new("12").variant(BadgeVariant::Info)),
                    nav_item("drafts", "Drafts"),
                    nav_item("archive", "Archive").description("Older than 30 days"),
                    ListItem::new("trash", "Trash")
                        .disabled(true)
                        .end_content(Badge::new("Soon")),
                ]),
            )
            .child(
                List::new("list-shortcuts")
                    .dividers(true)
                    .density(ListDensity::Compact)
                    .items([
                        ListItem::new("search", "Search")
                            .description("Find anything")
                            .align(ItemAlign::FirstLine)
                            .start_content(Kbd::new("mod+k")),
                        ListItem::new("palette", "Command palette")
                            .start_content(Kbd::new("mod+shift+p")),
                    ]),
            )
            .child(
                List::new("list-steps")
                    .list_style(ListStyle::Decimal)
                    .items([
                        ListItem::new("step-install", "Install the crate"),
                        ListItem::new("step-init", "Call gpui_asterism::init"),
                        ListItem::new("step-root", "Wrap the window in a Root"),
                    ]),
            )
            .child(
                List::new("list-groceries")
                    .animated_layout(true)
                    .dividers(true)
                    .reorderable(
                        Reorderable::new(cx.listener(|this, step: &ReorderMove, _, cx| {
                            let rows = &mut this.groceries;
                            if let Some(at) = rows.iter().position(|r| *r == step.key.as_ref()) {
                                let row = rows.remove(at);
                                // `to` counts the header row, which stays first.
                                rows.insert(step.to.saturating_sub(1).min(rows.len()), row);
                                cx.notify();
                            }
                        }))
                        .is_reorderable(|key| key != "header"),
                    )
                    .item(
                        ListItem::new("groceries-header", "Groceries")
                            .description(
                                "Drag a handle, or press Enter on it and use the arrow keys",
                            )
                            .item_key("header"),
                    )
                    .items(
                        self.groceries
                            .iter()
                            .map(|&key| ListItem::new(key, key).item_key(key)),
                    ),
            )
            .child(
                ScrollableArea::new("list-orders-scroll", "Orders")
                    .height(px(240.0))
                    .child(
                        List::new("list-orders")
                            .header("Ten thousand orders, only those in view built")
                            .dividers(true)
                            .virtual_items(10_000, |index, _, _| {
                                ListItem::new(index, format!("Order {}", index + 1))
                                    .description("Ready to ship")
                                    .on_click(|_, _, _| {})
                            }),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn trees(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let file = |name: &'static str| {
            TreeListItem::new(name, name)
                .selected(self.open_file == name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_file = name.into();
                    cx.notify();
                }))
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                TreeList::new("tree-files")
                    .header("Files")
                    .animated_layout(true)
                    .items([
                        TreeListItem::new("src", "src").expanded(true).items([
                            TreeListItem::new("components", "components")
                                .expanded(true)
                                .items([
                                    file("button.rs"),
                                    file("tree_list.rs")
                                        .end_content(Badge::new("New").variant(BadgeVariant::Info)),
                                ]),
                            TreeListItem::new("theme", "theme").items([file("mod.rs")]),
                            file("lib.rs"),
                        ]),
                        TreeListItem::new("target", "target")
                            .description("Ignored by git")
                            .disabled(true),
                        file("README.md"),
                    ]),
            )
            .child(
                TreeList::new("tree-teams")
                    .aria_label("Teams")
                    .animated_layout(true)
                    .variant(TreeListVariant::NoGuides)
                    .density(TreeListDensity::Compact)
                    .item(
                        TreeListItem::new("design", "Design")
                            .expanded(true)
                            .end_content(Badge::new("2"))
                            .items([
                                TreeListItem::new("systems", "Systems").start_content(
                                    StatusDot::new(
                                        "team-systems",
                                        StatusDotVariant::Success,
                                        "Online",
                                    ),
                                ),
                                TreeListItem::new("research", "Research").start_content(
                                    StatusDot::new(
                                        "team-research",
                                        StatusDotVariant::Warning,
                                        "Away",
                                    ),
                                ),
                            ]),
                    )
                    .item(
                        TreeListItem::new("engineering", "Engineering")
                            .item(TreeListItem::new("platform", "Platform")),
                    ),
            )
            .into_any_element()
    }
}
