//! Components that place others.

use gpui_asterism::*;

use crate::{Gallery, HOSTS, row};

/// A labelled box, for the stacks and grids to place.
fn tile(label: &'static str, cx: &App) -> Div {
    let t = cx.tokens();
    div()
        .px(px(t.space.s3))
        .py(px(t.space.s2))
        .rounded(px(t.radius.element))
        .bg(t.color.background_muted.hsla())
        .child(Text::new(label))
}

impl Gallery {
    pub(super) fn centers(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        row()
            .child(
                Center::new()
                    .w(px(160.0))
                    .h(px(80.0))
                    .bg(cx.tokens().color.background_muted.hsla())
                    .child(Spinner::new("center-spinner")),
            )
            .child(
                Center::new()
                    .axis(CenterAxis::Vertical)
                    .w(px(160.0))
                    .h(px(80.0))
                    .padding(SpacingStep::S3)
                    .bg(cx.tokens().color.background_muted.hsla())
                    .child(Badge::new("Vertical")),
            )
            .into_any_element()
    }

    pub(super) fn ratios(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        row()
            .items_start()
            .child(
                div().w(px(200.0)).child(
                    AspectRatio::new(16.0 / 9.0)
                        .fit(AspectRatioFit::Center)
                        .bg(cx.tokens().color.background_muted.hsla())
                        .child(Badge::new("16:9")),
                ),
            )
            .child(
                div().w(px(112.0)).child(
                    AspectRatio::new(1.0)
                        .fit(AspectRatioFit::Center)
                        .bg(cx.tokens().color.background_muted.hsla())
                        .child(Badge::new("1:1")),
                ),
            )
            .into_any_element()
    }

    pub(super) fn carousels(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        const PORTS: [(&str, &str); 7] = [
            ("Lisbon", "Two nights in the old harbor"),
            ("Funchal", "Gardens above the sea"),
            ("Las Palmas", "Fresh water and fruit"),
            ("Mindelo", "Music along the quay"),
            ("Recife", "First land after the crossing"),
            ("Salvador", "A week ashore"),
            ("Santos", "The end of the line"),
        ];
        let ports = || {
            PORTS.map(|(port, note)| {
                Card::new().w(px(220.0)).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(Heading::new(4, port))
                        .child(Text::new(note).color(TextColor::Secondary)),
                )
            })
        };
        let handle = CarouselHandle::new();
        let last = handle.clone();
        div()
            .w(px(560.0))
            .max_w_full()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                Carousel::new("ports")
                    .label("Ports of call")
                    .gap(SpacingStep::S3)
                    .has_snap(true)
                    .handle(&handle)
                    .children(ports()),
            )
            .child(
                row()
                    .child(
                        Button::new("first-port", "First port")
                            .on_click(move |_, window, cx| handle.scroll_to(0, window, cx)),
                    )
                    .child(
                        Button::new("last-port", "Last port").on_click(move |_, window, cx| {
                            last.scroll_to(PORTS.len() - 1, window, cx)
                        }),
                    ),
            )
            .child(
                Carousel::new("ports-loop")
                    .label("Ports of call, around and around")
                    .gap(SpacingStep::S3)
                    .padding(SpacingStep::S4)
                    .has_loop(true)
                    .children(ports()),
            )
            .into_any_element()
    }

    pub(super) fn overflow_lists(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let overflow_room = self.overflow_room;
        const ACTIONS: [&str; 6] = ["Save", "Share", "Duplicate", "Export", "Archive", "Print"];
        const TEAMS: [&str; 9] = [
            "Design",
            "Research",
            "Engineering",
            "Marketing",
            "Finance",
            "Operations",
            "Legal",
            "Support",
            "Sales",
        ];
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_4()
            .w_full()
            .child(
                Slider::new("overflow-room", "Width")
                    .value(overflow_room)
                    .min(120.0)
                    .max(560.0)
                    .width(px(300.0))
                    .format_value(|v| SharedString::from(format!("{v:.0}px")))
                    .on_change(cx.listener(|this, next: &SliderValue, _, cx| {
                        this.overflow_room = next.end();
                        cx.notify();
                    })),
            )
            .child(
                div().w(px(overflow_room)).max_w_full().child(
                    OverflowList::new("overflow-actions")
                        .children(ACTIONS.map(|name| Button::new(name, name)))
                        .overflow_renderer(|folded, _, _| {
                            DropdownMenu::new("overflow-more")
                                .button(
                                    Button::new(
                                        "overflow-more-button",
                                        format!("+{}", folded.len()),
                                    )
                                    .variant(ButtonVariant::Ghost),
                                )
                                .children(
                                    folded
                                        .iter()
                                        .map(|&place| DropdownMenuItem::new(ACTIONS[place])),
                                )
                        }),
                ),
            )
            .child(
                div().w(px(overflow_room)).max_w_full().child(
                    OverflowList::new("overflow-teams")
                        .max_rows(2)
                        .children(TEAMS.map(|name| Token::new(name, name)))
                        .overflow_renderer(|folded, _, _| {
                            Token::new("overflow-count", format!("+{}", folded.len()))
                        }),
                ),
            )
            .into_any_element()
    }

    pub(super) fn overlays(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let overlay_media = || {
            div()
                .w(px(200.0))
                .h(px(120.0))
                .rounded(px(cx.tokens().radius.container))
                .bg(cx.tokens().color.background_muted.hsla())
        };
        let overlay_radius = px(cx.tokens().radius.container);
        row()
            .items_start()
            .child(
                Overlay::new(
                    "overlay-always",
                    Button::new("overlay-view", "Quick view").variant(ButtonVariant::Ghost),
                )
                .radius(overlay_radius)
                .child(overlay_media()),
            )
            .child(
                Overlay::new("overlay-hover", Text::new("Hover or focus to see me"))
                    .show_on(OverlayShowOn::Hover)
                    .position(OverlayPosition::Bottom)
                    .align(OverlayAlign::Start)
                    .radius(overlay_radius)
                    .child(overlay_media()),
            )
            .child(
                Overlay::new("overlay-light", Text::new("Draft"))
                    .scrim(OverlayScrim::Light)
                    .align(OverlayAlign::Center)
                    .radius(overlay_radius)
                    .child(overlay_media()),
            )
            .into_any_element()
    }

    pub(super) fn scrollable_areas(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .gap_5()
            .child(
                ScrollableArea::new("scroll-activity", "Activity")
                    .width(px(240.0))
                    .height(px(120.0))
                    .padding(SpacingStep::S3)
                    .children(
                        (1..=10)
                            .map(|i| Text::new(format!("Entry {i}: deployed build {}", 100 + i))),
                    ),
            )
            .child(
                ScrollableArea::new("scroll-log", "Log")
                    .axis(ScrollAxis::Both)
                    .width(px(240.0))
                    .height(px(120.0))
                    .padding(SpacingStep::S3)
                    .children((1..=8).map(|i| {
                        Text::new(format!(
                            "{i:02} GET /api/builds/{} 200 in {}ms from the deploy runner",
                            100 + i,
                            12 * i
                        ))
                    })),
            )
            .into_any_element()
    }

    pub(super) fn sections(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        row()
            .items_start()
            .child(
                Card::new()
                    .w(px(300.0))
                    .gap_3()
                    .child(
                        Toolbar::new("card-toolbar", "Document")
                            .dividers([SectionDivider::Bottom])
                            .start(
                                Button::new("toolbar-back", "Back").variant(ButtonVariant::Ghost),
                            )
                            .center(Text::new("Draft").role(TextRole::Label))
                            .end(Button::new("toolbar-edit", "Edit").variant(ButtonVariant::Ghost))
                            .end(Button::new("toolbar-share", "Share")),
                    )
                    .child(
                        Text::new("Sections reach the card's edges.").color(TextColor::Secondary),
                    )
                    .child(
                        Section::new()
                            .variant(SectionVariant::Muted)
                            .dividers([SectionDivider::Top])
                            .child(Text::new("A muted footer section.").role(TextRole::Supporting)),
                    ),
            )
            .child(
                div().w(px(220.0)).child(
                    Toolbar::new("tools", "Tools")
                        .orientation(Axis::Vertical)
                        .variant(SectionVariant::Muted)
                        .start(Button::new("tool-select", "Select").variant(ButtonVariant::Ghost))
                        .start(Button::new("tool-draw", "Draw").variant(ButtonVariant::Ghost))
                        .end(Button::new("tool-erase", "Erase").variant(ButtonVariant::Secondary)),
                ),
            )
            .into_any_element()
    }

    pub(super) fn layouts(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        row()
            .items_start()
            .child(
                Card::new().w(px(260.0)).child(
                    Layout::new()
                        .header(LayoutHeader::new().child(Heading::new(4, "Files")))
                        .content(
                            LayoutContent::new().child(
                                Text::new(
                                    "Without a divider the header shares one gap with \
                                 the content.",
                                )
                                .color(TextColor::Secondary),
                            ),
                        )
                        .footer(
                            LayoutFooter::new()
                                .has_divider(true)
                                .child(row().child(Button::new("layout-add", "Add file"))),
                        ),
                ),
            )
            .child(
                Card::new().w(px(340.0)).child(
                    Layout::new()
                        .header(
                            LayoutHeader::new()
                                .has_divider(true)
                                .child(Heading::new(4, "Mail")),
                        )
                        .start(
                            LayoutPanel::new().width(px(110.0)).has_divider(true).child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(Text::new("Inbox").role(TextRole::Label))
                                    .child(Text::new("Sent").color(TextColor::Secondary))
                                    .child(Text::new("Archive").color(TextColor::Secondary)),
                            ),
                        )
                        .content(
                            LayoutContent::new().child(
                                Text::new(
                                    "Regions take the card's padding, and dividers reach \
                                 its edges.",
                                )
                                .color(TextColor::Secondary),
                            ),
                        ),
                ),
            )
            .into_any_element()
    }

    pub(super) fn stacks(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let tile = |label| tile(label, cx);
        VStack::new()
            .gap(SpacingStep::S3)
            .child(
                HStack::new()
                    .gap(SpacingStep::S2)
                    .child(tile("One"))
                    .child(tile("Two"))
                    .child(tile("Three")),
            )
            .child(
                HStack::new()
                    .justify(StackAlign::Between)
                    .v_align(StackAlign::Center)
                    .child(Text::new("Spread to the edges"))
                    .child(Button::new("stack-action", "Action").size(ElementSize::Sm)),
            )
            .child(
                HStack::new()
                    .gap(SpacingStep::S2)
                    .child(tile("Static"))
                    .child(
                        StackItem::new()
                            .size(StackItemSize::Fill)
                            .child(tile("Fills the rest")),
                    )
                    .child(tile("Static")),
            )
            .into_any_element()
    }

    pub(super) fn grids(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let tile = |label| tile(label, cx);
        VStack::new()
            .w(px(440.0))
            .max_w_full()
            .gap(SpacingStep::S3)
            .child(
                Grid::new("grid-responsive")
                    .columns(GridColumns::min_width(120.0).max(4))
                    .gap(SpacingStep::S2)
                    .children(["One", "Two", "Three", "Four", "Five", "Six"].map(tile)),
            )
            .child(
                Grid::new("grid-masonry")
                    .columns(3)
                    .gap(SpacingStep::S2)
                    .row_height(44.0)
                    .span(GridSpan::new().rows(2).child(tile("Two rows").h_full()))
                    .child(tile("One"))
                    .child(tile("Two"))
                    .span(GridSpan::new().columns(2).child(tile("Two columns"))),
            )
            .into_any_element()
    }

    pub(super) fn collapsibles(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        VStack::new()
            .gap(SpacingStep::S5)
            .child(
                CollapsibleGroup::new("faq")
                    .animated_layout(true)
                    .dividers(true)
                    .default_value(["shipping"])
                    .child(
                        Collapsible::new("faq-shipping", "Shipping")
                            .value("shipping")
                            .child(Text::new("Orders ship in two business days.")),
                    )
                    .child(
                        Collapsible::new("faq-returns", "Returns")
                            .value("returns")
                            .child(Text::new("Return anything within thirty days, free.")),
                    )
                    .child(
                        Collapsible::new("faq-warranty", "Warranty")
                            .value("warranty")
                            .child(Text::new("Every product carries a one-year warranty.")),
                    ),
            )
            .child(
                Collapsible::new("collapsible-start", "Chevron at the start")
                    .chevron_position(CollapsibleChevronPosition::Start)
                    .default_open(false)
                    .child(Text::new("Opens and closes on its own.")),
            )
            .into_any_element()
    }

    pub(super) fn dividers(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(Divider::horizontal())
            .child(Divider::horizontal().variant(DividerVariant::Strong))
            .child(Divider::horizontal().label("or"))
            .child(Divider::horizontal().full_bleed(true))
            .child(
                row()
                    .h(px(40.0))
                    .child(Text::new("Left"))
                    .child(Divider::vertical())
                    .child(Text::new("Right")),
            )
            .into_any_element()
    }

    pub(super) fn resizables(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let t = cx.tokens();
        let (_name, _region, _status, _uptime) = HOSTS[self.drawer_host];
        let pane = |region: &Resizable, state: ResizableState| {
            LayoutPanel::new()
                .resizable(region)
                .child(Text::new(format!("{:.0}px", state.size)).color(TextColor::Secondary))
        };
        let sidebar = Resizable::new("gallery-resize-sidebar", self.resize_sidebar)
            .min_size(120.0)
            .max_size(320.0)
            .collapsible(true)
            .on_change(cx.listener(|this, next: &ResizableState, _, cx| {
                this.resize_sidebar = *next;
                cx.notify();
            }));
        let inspector = Resizable::new("gallery-resize-inspector", self.resize_inspector)
            .min_size(80.0)
            .max_size(240.0)
            .snaps([80.0, 160.0, 240.0])
            .on_change(cx.listener(|this, next: &ResizableState, _, cx| {
                this.resize_inspector = *next;
                cx.notify();
            }));
        let console = Resizable::new("gallery-resize-console", self.resize_console)
            .min_size(40.0)
            .max_size(120.0)
            .on_change(cx.listener(|this, next: &ResizableState, _, cx| {
                this.resize_console = *next;
                cx.notify();
            }));
        div()
            .h(px(260.0))
            .rounded(px(t.radius.container))
            .border(px(t.size.border_width))
            .border_color(t.color.border.hsla())
            .bg(t.color.background_surface.hsla())
            .overflow_hidden()
            .flex()
            .child(pane(&sidebar, self.resize_sidebar))
            .child(ResizeHandle::new(&sidebar).has_divider(true))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div().flex_1().min_h_0().child(
                            LayoutContent::new()
                                .child("Drag a handle, or Tab to one and use the arrows."),
                        ),
                    )
                    .child(
                        ResizeHandle::new(&console)
                            .direction(Axis::Vertical)
                            .reversed(true)
                            .has_divider(true)
                            .pill_placement(PillPlacement::Center),
                    )
                    .child(
                        div()
                            .flex_none()
                            .h(px(console.size()))
                            .p(px(t.space.s3))
                            .child(Text::new("Console").color(TextColor::Secondary)),
                    ),
            )
            .child(
                ResizeHandle::new(&inspector)
                    .reversed(true)
                    .has_divider(true)
                    .always_visible(false),
            )
            .child(pane(&inspector, self.resize_inspector))
            .into_any_element()
    }
}
