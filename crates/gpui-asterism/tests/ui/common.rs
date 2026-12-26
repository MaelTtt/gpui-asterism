//! What the tests share: mounting a view, input, and reading what was drawn.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui_asterism::{
    ActiveTheme as _, AnyElement, AppContext as _, AsterismStyled as _, Button, ColorExt as _,
    ContainScroll as _, Context, Date, Dialog, DialogHeader, DialogPurpose, DropdownMenu,
    DropdownMenuCheckboxItem, DropdownMenuDivider, DropdownMenuItem, DropdownMenuItemVariant,
    DropdownMenuRadioGroup, DropdownMenuRadioItem, InteractiveElement as _, IntoElement,
    KeyDownEvent, KeyUpEvent, Keystroke, List, ListItem, Modifiers, MouseButton, NumberInput,
    ParentElement as _, Popover, Render, Reorderable, Role, ScrollHandle, SearchSource,
    SearchableItem, SegmentedControl, SegmentedControlItem, SegmentedControlLayout, SharedString,
    StatefulInteractiveElement as _, Styled as _, Switch, Tab, TabList, Table, TableColumn,
    TableRow, TestAppContext, Text, TextInput, Time, Tooltip, TopNav, TopNavItem, TopNavMegaMenu,
    TopNavMegaMenuFeaturedCard, TopNavMegaMenuItem, TopNavMenu, TopNavMenuItem, TreeList,
    TreeListItem, Typeahead, VisualTestContext, Window, base::Root, div, point, px,
    test::TestQueryExt as _,
};

/// One control at the window's top-left corner.
pub(crate) struct Harness {
    pub(crate) build: Box<dyn Fn() -> AnyElement>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size(px(300.0))
            .asterism_page(cx)
            .tab_group()
            .child((self.build)())
    }
}

pub(crate) fn mount(
    cx: &mut TestAppContext,
    build: impl Fn() -> AnyElement + 'static,
) -> &mut VisualTestContext {
    cx.update(gpui_asterism::init);
    let (_, cx) = cx.add_window_view(move |_, _| Harness {
        build: Box::new(build),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx
}

/// [`mount`] under the window root `open_window` adds, which moves focus
/// with Tab and Shift-Tab.
pub(crate) fn mount_in_root(
    cx: &mut TestAppContext,
    build: impl Fn() -> AnyElement + 'static,
) -> &mut VisualTestContext {
    cx.update(gpui_asterism::init);
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let harness = cx.new(|_| Harness {
            build: Box::new(build),
        });
        Root::new(harness, window, cx)
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx
}

pub(crate) fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke =
        cx.update(|_, cx| Keystroke::parse_with_os(key, cx.platform_info().os).unwrap());
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

pub(crate) fn click(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_click(point(px(x), px(y)), Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// How many arcs the window turns in the scene it last drew.
pub(crate) fn turning_arcs(window: &Window) -> usize {
    window
        .rendered_scene()
        .monochrome_sprites
        .iter()
        .filter(|sprite| sprite.animation != gpui::SpriteAnimationId::NONE)
        .count()
}

/// The name of the button, field or segment that has focus.
pub(crate) fn focused_label(cx: &mut VisualTestContext) -> Option<String> {
    [Role::Button, Role::TextInput, Role::RadioButton]
        .into_iter()
        .find_map(|role| focused_of(cx, role))
}

/// The center of the one element named `label`.
pub(crate) fn center_of_label(cx: &mut VisualTestContext, label: &str) -> (f32, f32) {
    let center = cx.update(|window, _| window.find_by_label(label).bounds().center());
    (f32::from(center.x), f32::from(center.y))
}

/// Frames past a toast's exit, which removes it once drawn out.
pub(crate) fn settle_toasts(cx: &mut VisualTestContext) {
    for _ in 0..6 {
        wait(cx, 200);
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

pub(crate) fn write(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_input(text);
    settle(cx);
}

pub(crate) fn listed(cx: &mut VisualTestContext, name: &str) -> bool {
    accessibility_nodes(cx).iter().any(|(node, _)| node == name)
}

pub(crate) fn people() -> gpui_asterism::ChatComposerTrigger {
    use gpui_asterism::{ChatComposerToken, ChatComposerTrigger};
    let people = [
        SearchableItem::new("ada", "Ada Lovelace"),
        SearchableItem::new("alan", "Alan Turing"),
        SearchableItem::new("grace", "Grace Hopper"),
    ];
    ChatComposerTrigger::new('@', people, |person| {
        ChatComposerToken::new(format!("@{}", person.id()), person.label().clone())
    })
    .menu_label("People")
    .deserialize(|word| {
        (word == "@ada").then(|| ChatComposerToken::new(word.to_owned(), "Ada Lovelace"))
    })
}

/// A switch whose value lives in `checked`, counting its reports in
/// `changes`; `configure` adds the options under test.
pub(crate) fn switch(
    checked: &Rc<Cell<bool>>,
    changes: &Rc<Cell<usize>>,
    configure: impl Fn(Switch) -> Switch + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (checked, changes) = (checked.clone(), changes.clone());
    move || {
        let (store, changes) = (checked.clone(), changes.clone());
        configure(
            Switch::new("wifi", "A")
                .checked(checked.get())
                .on_change(move |value, _, _| {
                    store.set(*value);
                    changes.set(changes.get() + 1);
                }),
        )
        .into_any_element()
    }
}

/// A fill-layout segmented control across the 300px harness: Day, Week,
/// Month (disabled), each about 97px wide, whose value lives in `value`.
pub(crate) fn segmented(
    value: &Rc<RefCell<SharedString>>,
    changes: &Rc<Cell<usize>>,
    disabled: bool,
) -> impl Fn() -> AnyElement + 'static {
    let (value, changes) = (value.clone(), changes.clone());
    move || {
        let (store, changes) = (value.clone(), changes.clone());
        SegmentedControl::new("view", "View")
            .layout(SegmentedControlLayout::Fill)
            .disabled(disabled)
            .value(value.borrow().clone())
            .item(SegmentedControlItem::new("day", "Day"))
            .item(SegmentedControlItem::new("week", "Week"))
            .item(SegmentedControlItem::new("month", "Month").disabled(true))
            .on_change(move |picked, _, _| {
                *store.borrow_mut() = picked.clone();
                changes.set(changes.get() + 1);
            })
            .into_any_element()
    }
}

/// A tab list whose value lives in `value`: Home, Activity, and Team
/// (disabled). Reports every pick to `picks`.
pub(crate) fn tab_list(
    value: &Rc<RefCell<SharedString>>,
    picks: &Rc<RefCell<Vec<SharedString>>>,
) -> impl Fn() -> AnyElement + 'static {
    let (value, picks) = (value.clone(), picks.clone());
    move || {
        let (store, picks) = (value.clone(), picks.clone());
        TabList::new("sections")
            .value(value.borrow().clone())
            .tab(Tab::new("home", "Home"))
            .tab(Tab::new("activity", "Activity"))
            .tab(Tab::new("team", "Team").disabled(true))
            .on_change(move |picked, _, _| {
                *store.borrow_mut() = picked.clone();
                picks.borrow_mut().push(picked.clone());
            })
            .into_any_element()
    }
}

/// The quads with a border in the focus outline color: the focus ring's.
pub(crate) fn focus_ring_quads(
    cx: &mut VisualTestContext,
) -> Vec<gpui::Bounds<gpui::ScaledPixels>> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let ring = cx.tokens().focus.outline_color.hsla();
        window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.border_color == ring && q.border_widths != Default::default())
            .map(|q| q.bounds)
            .collect()
    })
}

/// A 200px tab list of eight tabs that scrolls, with `value` selected.
pub(crate) fn scrolling_tab_list(value: &'static str) -> impl Fn() -> AnyElement + 'static {
    move || {
        let tabs = [
            "Overview",
            "Activity",
            "Members",
            "Settings",
            "Billing",
            "Integrations",
            "Security",
            "Notifications",
        ];
        div()
            .w(px(200.0))
            .child(tabs.into_iter().fold(
                TabList::new("sections").value(value.to_lowercase()),
                |list, label| list.tab(Tab::new(label.to_lowercase(), label)),
            ))
            .into_any_element()
    }
}

/// A text input whose value lives in `value`; `accept` decides whether an
/// edit is stored. Reports every edit to `reported`.
pub(crate) fn text_input(
    value: &Rc<RefCell<SharedString>>,
    reported: &Rc<RefCell<Vec<SharedString>>>,
    accept: bool,
    configure: impl Fn(TextInput) -> TextInput + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (value, reported) = (value.clone(), reported.clone());
    move || {
        let (store, reported) = (value.clone(), reported.clone());
        configure(
            TextInput::new("name", "Name")
                .value(value.borrow().clone())
                .on_change(move |next, _, _| {
                    reported.borrow_mut().push(next.clone());
                    if accept {
                        *store.borrow_mut() = next.clone();
                    }
                }),
        )
        .into_any_element()
    }
}

// The label is one 20px line above the field.
pub(crate) const FIELD: (f32, f32) = (40.0, 44.0);

/// A number input whose value lives in `value`; every report goes to
/// `reported`.
pub(crate) fn number_input(
    value: &Rc<Cell<Option<f64>>>,
    reported: &Rc<RefCell<Vec<Option<f64>>>>,
    configure: impl Fn(NumberInput) -> NumberInput + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (value, reported) = (value.clone(), reported.clone());
    move || {
        let (store, reported) = (value.clone(), reported.clone());
        configure(
            NumberInput::new("quantity", "Quantity")
                .width(px(240.0))
                .value(value.get())
                .on_change(move |next, _, _| {
                    reported.borrow_mut().push(*next);
                    store.set(*next);
                }),
        )
        .into_any_element()
    }
}

pub(crate) fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Whether the `width`-wide marker block paints.
pub(crate) fn shows_block(cx: &mut VisualTestContext, width: f32) -> bool {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .any(|q| (q.bounds.size.width.0 / scale - width).abs() < 0.01)
    })
}

pub(crate) fn marker(width: f32) -> impl IntoElement {
    div().w(px(width)).h(px(10.0)).bg(gpui_asterism::red())
}

/// A popover whose content records each frame it paints in.
pub(crate) fn popover(
    painted: &Rc<Cell<bool>>,
    configure: impl Fn(Popover) -> Popover + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let painted = painted.clone();
    move || {
        let painted = painted.clone();
        configure(
            Popover::new("details", Button::new("trigger", "Details")).content(
                div().size(px(40.0)).child(
                    gpui_asterism::canvas(move |_, _, _| painted.set(true), |_, _, _, _| {})
                        .size_full(),
                ),
            ),
        )
        .into_any_element()
    }
}

/// A dialog whose open state is `open`, reporting each request to close it
/// into `requests`, with a header close button when `close_button`.
pub(crate) fn dialog(
    open: &Rc<Cell<bool>>,
    requests: &Rc<RefCell<Vec<bool>>>,
    purpose: DialogPurpose,
    close_button: bool,
) -> impl Fn() -> AnyElement + 'static {
    let (open, requests) = (open.clone(), requests.clone());
    move || {
        let report = {
            let (open, requests) = (open.clone(), requests.clone());
            move |next: &bool, _: &mut Window, _: &mut gpui_asterism::App| {
                requests.borrow_mut().push(*next);
                open.set(*next);
            }
        };
        let header = DialogHeader::new("header", "Delete file?");
        let header = if close_button {
            header.on_open_change(report.clone())
        } else {
            header
        };
        let opener = Button::new("opener", "Open").on_click({
            let open = open.clone();
            move |_, _, _| open.set(true)
        });
        div()
            .child(opener)
            .child(
                Dialog::new("dialog")
                    .open(open.get())
                    .purpose(purpose)
                    .on_open_change(report)
                    .header(header)
                    .child(Text::new("The file moves to the trash.")),
            )
            .into_any_element()
    }
}

/// The drawer's panel: the widest window-tall quad in the surface color.
pub(crate) fn drawer_panel(cx: &mut VisualTestContext) -> Option<gpui_asterism::Bounds<f32>> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let height = f32::from(window.viewport_size().height);
        let surface = cx.tokens().color.background_surface.hsla();
        window
            .rendered_scene()
            .quads
            .iter()
            .map(|q| (q.background.as_solid(), q.bounds.map(|v| v.0 / scale)))
            .filter(|(color, b)| *color == Some(surface) && (b.size.height - height).abs() < 0.5)
            .map(|(_, b)| b)
            .max_by(|a, b| a.size.width.total_cmp(&b.size.width))
    })
}

/// The top edge of the quad painted in exactly `color`.
pub(crate) fn quad_top(cx: &mut VisualTestContext, color: gpui_asterism::Hsla) -> Option<f32> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .find(|q| q.background.as_solid() == Some(color))
            .map(|q| q.bounds.origin.y.0 / scale)
    })
}

/// A dropdown menu logging each chosen row into `chosen` and each open
/// request into `opened`: Edit, Duplicate (disabled), Archive, Delete, a
/// checkbox row and two radio rows.
pub(crate) fn dropdown(
    chosen: &Rc<RefCell<Vec<String>>>,
    opened: &Rc<RefCell<Vec<bool>>>,
) -> impl Fn() -> AnyElement + 'static {
    let (chosen, opened) = (chosen.clone(), opened.clone());
    move || {
        let item = |label: &'static str| {
            let chosen = chosen.clone();
            DropdownMenuItem::new(label)
                .on_click(move |_, _, _| chosen.borrow_mut().push(label.into()))
        };
        let (on_check, on_view, opened) = (chosen.clone(), chosen.clone(), opened.clone());
        DropdownMenu::new("actions")
            .button(Button::new("actions-button", "Actions"))
            .on_open_change(move |open, _, _| opened.borrow_mut().push(*open))
            .child(item("Edit"))
            .child(item("Duplicate").disabled(true))
            .child(item("Archive"))
            .child(item("Delete").variant(DropdownMenuItemVariant::Destructive))
            .child(DropdownMenuDivider::new())
            .child(
                DropdownMenuCheckboxItem::new("Owner").on_change(move |checked, _, _| {
                    on_check.borrow_mut().push(format!("owner {checked}"))
                }),
            )
            .child(
                DropdownMenuRadioGroup::new("View")
                    .value("grid")
                    .on_change(move |value, _, _| {
                        on_view.borrow_mut().push(format!("view {value}"))
                    })
                    .child(DropdownMenuRadioItem::new("grid", "Grid"))
                    .child(DropdownMenuRadioItem::new("list", "List")),
            )
            .into_any_element()
    }
}

/// Draws twice: a popup shows its content from the frame after it opens.
pub(crate) fn settle(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

pub(crate) fn press_settled(cx: &mut VisualTestContext, key: &str) {
    press(cx, key);
    settle(cx);
}

pub(crate) type At = gpui::Point<gpui::Pixels>;

/// Moves the pointer over the control labeled `label` with `button` held.
pub(crate) fn slide_to(cx: &mut VisualTestContext, label: &str, button: MouseButton) -> At {
    let (x, y) = center_of(cx, label);
    let at = point(px(x), px(y));
    cx.simulate_mouse_move(at, Some(button), Modifiers::default());
    settle(cx);
    settle(cx);
    at
}

/// Presses `button` at `at` and waits out the entrance of what it opens.
pub(crate) fn hold(cx: &mut VisualTestContext, at: At, button: MouseButton) {
    cx.simulate_mouse_down(at, button, Modifiers::default());
    settle(cx);
    wait(cx, 500);
    settle(cx);
}

pub(crate) fn let_go(cx: &mut VisualTestContext, at: At, button: MouseButton) {
    cx.simulate_mouse_up(at, button, Modifiers::default());
    settle(cx);
}

pub(crate) fn right_click(cx: &mut VisualTestContext, x: f32, y: f32) {
    let at = point(px(x), px(y));
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    settle(cx);
    // Wait out the entrance, which slides the menu into place.
    wait(cx, 500);
    settle(cx);
}

/// The open menu's surface: the widest quad painted in the popover color.
pub(crate) fn menu_surface(cx: &mut VisualTestContext) -> Option<gpui_asterism::Bounds<f32>> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let popover = cx.tokens().color.background_popover.hsla();
        window
            .rendered_scene()
            .quads
            .iter()
            .map(|q| (q.background.as_solid(), q.bounds.map(|v| v.0 / scale)))
            .filter(|(color, _)| *color == Some(popover))
            .map(|(_, b)| b)
            .max_by(|a, b| a.size.width.total_cmp(&b.size.width))
    })
}

pub(crate) fn clipboard(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

/// The name of the focused control among those of `role`.
pub(crate) fn focused_of(cx: &mut VisualTestContext, role: Role) -> Option<String> {
    cx.update(|window, _| {
        window
            .find_all_by_role(role)
            .iter()
            .find(|control| control.focused() == Some(true))
            .map(|control| control.label().unwrap().to_string())
    })
}

pub(crate) fn is_shown(cx: &mut VisualTestContext, label: &str) -> bool {
    settle(cx);
    cx.update(|window, _| window.try_find_by_label(label).is_some())
}

pub(crate) const HEADING_MENU: &str = "Harbor, Open menu";

/// A bar with a "Products" menu, a "Services" mega menu and an "After" item.
/// `presses` counts what is picked, and `changes` each opening and closing
/// of the mega menu.
pub(crate) fn nav_menus(
    presses: &Rc<Cell<usize>>,
    changes: &Rc<RefCell<Vec<bool>>>,
) -> impl Fn() -> TopNav + Clone + 'static {
    let (presses, changes) = (presses.clone(), changes.clone());
    move || {
        let changes = changes.clone();
        let press = |by: usize| {
            let presses = presses.clone();
            move |_: &gpui::ClickEvent, _: &mut Window, _: &mut gpui_asterism::App| {
                presses.set(presses.get() + by);
            }
        };
        TopNav::new("nav")
            .child(
                TopNavMenu::new("products", "Products").items([
                    TopNavMenuItem::new("Analytics").href("https://example.com/analytics"),
                    TopNavMenuItem::new("Messaging").on_click(press(1)),
                    TopNavMenuItem::new("Keep")
                        .on_click(press(10))
                        .close_on_select(false),
                ]),
            )
            .child(
                TopNavMegaMenu::new("services", "Services")
                    .child(TopNavMegaMenuItem::new("pilotage", "Pilotage").on_click(press(100)))
                    .child(TopNavMegaMenuItem::new("hours", "Opening hours"))
                    .child(
                        TopNavMegaMenuItem::new("repairs", "Repairs").href("https://example.com"),
                    )
                    .featured(
                        TopNavMegaMenuFeaturedCard::new("card", "New")
                            .link("Read on", "https://example.com/new"),
                    )
                    .on_open_change(move |open, _, _| changes.borrow_mut().push(*open)),
            )
            .child(TopNavItem::new("after", "After").on_click(|_, _, _| {}))
    }
}

/// Where a tooltip's content painted in the last frame, if it showed.
pub(crate) type Shown = Rc<Cell<Option<gpui::Point<gpui::Pixels>>>>;

/// A tooltip whose content records where it paints.
pub(crate) fn tooltip(
    shown: &Shown,
    trigger: impl Fn() -> Tooltip + 'static,
    configure: impl Fn(Tooltip) -> Tooltip + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let shown = shown.clone();
    move || {
        let shown = shown.clone();
        configure(
            trigger().content(
                div().size(px(40.0)).child(
                    gpui_asterism::canvas(
                        move |bounds, _, _| shown.set(Some(bounds.center())),
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            ),
        )
        .into_any_element()
    }
}

pub(crate) fn hover(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// GPUI reports focus moves only in the active window, which a test window
/// is not until asked.
pub(crate) fn activate(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.activate_window();
        window.draw(cx).clear(cx);
    });
}

pub(crate) fn wait(cx: &mut VisualTestContext, ms: u64) {
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(ms));
    cx.run_until_parked();
}

/// What the window shows: the bounds and colors of the boxes and glyphs
/// inside its clip.
pub(crate) fn shown(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scene = window.rendered_scene();
        let boxes = scene.quads.iter().map(|quad| {
            let paint = format!("{:?} {:?}", quad.background, quad.border_color);
            (quad.bounds, quad.content_mask.bounds, paint)
        });
        let glyphs = scene.monochrome_sprites.iter().map(|glyph| {
            let paint = format!("{:?}", glyph.color);
            (glyph.bounds, glyph.content_mask.bounds, paint)
        });
        let subpixel = scene.subpixel_sprites.iter().map(|glyph| {
            let paint = format!("{:?}", glyph.color);
            (glyph.bounds, glyph.content_mask.bounds, paint)
        });
        let mut shown: Vec<_> = boxes
            .chain(glyphs)
            .chain(subpixel)
            .filter(|(bounds, mask, _)| bounds.intersects(mask))
            .map(|(bounds, _, paint)| format!("{bounds:?} {paint}"))
            .collect();
        shown.sort_unstable();
        shown
    })
}

/// `rows` in a view 300 wide and 200 tall that `handle` scrolls.
pub(crate) fn scrolled(handle: &ScrollHandle, rows: impl IntoElement) -> AnyElement {
    div()
        .id("view")
        .w(px(300.0))
        .h(px(200.0))
        .overflow_y_scroll()
        .track_scroll(handle)
        .contain_scroll(handle)
        .child(rows)
        .into_any_element()
}

/// What `rows` shows with ordinary rows and then with virtual ones must
/// match, wherever it is scrolled.
pub(crate) fn assert_virtual_rows_match(
    name: &str,
    cx: &mut VisualTestContext,
    handle: &ScrollHandle,
    is_virtual: &Cell<bool>,
) {
    let [eager, seen] = [false, true].map(|now| {
        is_virtual.set(now);
        handle.set_offset(point(px(0.0), px(0.0)));
        // A frame to measure the rows, and one that knows their height.
        shown(cx);
        let end = handle.max_offset().y;
        let looks = [px(0.0), px(37.0), px(1234.5), end].map(|y| {
            handle.set_offset(point(px(0.0), -y));
            shown(cx)
        });
        (end, looks)
    });
    assert_eq!(eager.0, seen.0, "{name} is as tall");
    for (at, (eager, seen)) in eager.1.iter().zip(&seen.1).enumerate() {
        assert!(eager.len() >= 5, "it shows rows: {eager:#?}");
        assert_eq!(eager, seen, "{name}, scroll {at}");
    }
}

/// A reorderable list of `order`'s rows, 240 wide, which applies each move
/// it reports.
pub(crate) fn mount_groceries<'a>(
    cx: &'a mut TestAppContext,
    order: &Rc<RefCell<Vec<&'static str>>>,
) -> &'a mut VisualTestContext {
    let order = order.clone();
    mount_in_root(cx, move || {
        let moves = order.clone();
        let reorderable = Reorderable::new(move |step, window, _| {
            let mut rows = moves.borrow_mut();
            let at = rows.iter().position(|r| *r == step.key.as_ref()).unwrap();
            let row = rows.remove(at);
            rows.insert(step.to, row);
            window.refresh();
        });
        div()
            .w(px(240.0))
            .child(
                List::new("groceries").reorderable(reorderable).items(
                    order
                        .borrow()
                        .iter()
                        .map(|&key| ListItem::new(key, key).item_key(key)),
                ),
            )
            .into_any_element()
    })
}

/// Rows are 36 tall; each handle's center sits 14 in from the end.
pub(crate) const HANDLE_X: f32 = 226.0;

/// Whether a quad painted exactly `color`.
pub(crate) fn paints(cx: &mut VisualTestContext, color: gpui_asterism::Hsla) -> bool {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let color = gpui::Background::from(color);
        window
            .rendered_scene()
            .quads
            .iter()
            .any(|q| q.background == color)
    })
}

/// The opacity and top edge of the layer surface painted in `color`, at
/// whatever alpha. A layer shows from the frame after it opens, so this
/// draws twice.
pub(crate) fn layer_surface(
    cx: &mut VisualTestContext,
    color: impl Fn(&gpui_asterism::tokens::Tokens) -> gpui_asterism::tokens::Color,
) -> Option<(f32, f32)> {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let surface = color(&cx.tokens()).hsla();
        window.rendered_scene().quads.iter().find_map(|q| {
            let color = q.background.as_solid()?;
            let same = (color.h - surface.h).abs() < 1e-4
                && (color.s - surface.s).abs() < 1e-4
                && (color.l - surface.l).abs() < 1e-4;
            same.then(|| {
                (
                    color.a / surface.a,
                    q.bounds.origin.y.0 / window.scale_factor(),
                )
            })
        })
    })
}

/// The nodes GPUI hands to screen readers, by id.
pub(crate) fn accessibility_tree(cx: &mut VisualTestContext) -> serde_json::Value {
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    let json = cx.update(|window, _| window.debug_a11y_tree_json());
    let mut tree: serde_json::Value = serde_json::from_str(&json.expect("a tree")).unwrap();
    tree["nodes"].take()
}

/// The nodes GPUI hands to screen readers, each by its name, with its
/// description.
pub(crate) fn accessibility_nodes(cx: &mut VisualTestContext) -> Vec<(String, Option<String>)> {
    let nodes = accessibility_tree(cx);
    let nodes = nodes.as_object().unwrap().values();
    let text = |node: &serde_json::Value, key: &str| node["aria"][key].as_str().map(str::to_owned);
    nodes
        .filter_map(|node| Some((text(node, "label")?, text(node, "description"))))
        .collect()
}

/// The nodes the next frame writes states on: whether a change is read out,
/// disabled, current, which GPUI's own dump leaves out.
pub(crate) fn written_nodes(cx: &mut VisualTestContext) -> Vec<gpui::accesskit::Node> {
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        window.refresh();
        gpui_asterism::aria::written(|| window.draw(cx).clear(cx))
    })
}

/// The names screen readers read out when they appear, and whether at once.
pub(crate) fn announced(cx: &mut VisualTestContext) -> Vec<(String, bool)> {
    use gpui::accesskit::Live;
    written_nodes(cx)
        .iter()
        .filter_map(|node| {
            let urgent = match node.live()? {
                Live::Assertive => true,
                Live::Polite => false,
                Live::Off => return None,
            };
            Some((node.label()?.to_owned(), urgent))
        })
        .collect()
}

/// The node named `label` among those the next frame writes states on.
pub(crate) fn written_node(cx: &mut VisualTestContext, label: &str) -> gpui::accesskit::Node {
    let nodes = written_nodes(cx);
    let node = nodes.iter().find(|node| node.label() == Some(label));
    node.unwrap_or_else(|| panic!("no states on {label}: {nodes:?}"))
        .clone()
}

/// The names of the buttons drawn, in their order on screen.
pub(crate) fn shown_buttons(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let mut buttons = cx.update(|window, _| {
        let buttons = window.find_all_by_role(Role::Button);
        let named = buttons
            .iter()
            .map(|button| (button.bounds().left(), button.label().unwrap().to_string()));
        named.collect::<Vec<_>>()
    });
    buttons.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    buttons.into_iter().map(|(_, name)| name).collect()
}

pub(crate) fn tooltip_surface(cx: &mut VisualTestContext) -> Option<(f32, f32)> {
    layer_surface(cx, |t| t.color.background_inverted)
}

/// The point of a [`mount_slider`] at `value`.
pub(crate) fn on_track(value: f32) -> At {
    point(px(10.0 + value * 2.0), px(10.0))
}

/// A 300px table of three flexible columns whose widths the app keeps,
/// merging each resize it reports.
pub(crate) fn resize_table(
    widths: &Rc<RefCell<Vec<(SharedString, f32)>>>,
    reports: &Rc<RefCell<Vec<Vec<(SharedString, f32)>>>>,
) -> AnyElement {
    let (kept, reports) = (widths.clone(), reports.clone());
    div()
        .w(px(300.0))
        .child(
            Table::new("resize-tbl")
                .columns([
                    TableColumn::new("a", "A"),
                    TableColumn::new("b", "B"),
                    TableColumn::new("c", "C"),
                ])
                .rows([TableRow::new("r").cells(["1", "2", "3"])])
                .column_widths(widths.borrow().clone())
                .on_column_resize_end(move |updates, window, _| {
                    reports.borrow_mut().push(updates.to_vec());
                    let mut kept = kept.borrow_mut();
                    for (key, width) in updates {
                        match kept.iter_mut().find(|(k, _)| k == key) {
                            Some(entry) => entry.1 = *width,
                            None => kept.push((key.clone(), *width)),
                        }
                    }
                    window.refresh();
                }),
        )
        .into_any_element()
}

/// Lets a popup that opened or closed show its content or go away.
pub(crate) fn settle_layers(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        settle(cx);
        wait(cx, 300);
    }
    settle(cx);
}

/// How many lists and dialogs are open.
pub(crate) fn open_layers(cx: &mut VisualTestContext) -> usize {
    ["ListBox", "Dialog"]
        .iter()
        .map(|role| nodes_with_role(cx, role).len())
        .sum()
}

/// The tooltip's surface once its entrance has played: it fades in from
/// nothing, which paints no quad.
pub(crate) fn settled_tooltip(cx: &mut VisualTestContext) -> Option<(f32, f32)> {
    wait(cx, 300);
    tooltip_surface(cx)
}

/// Balanced rows are 38px apart: `src` (`components` (`button.rs`,
/// `list.rs`), `lib.rs`), `tests` (`ui.rs`), `README.md`.
pub(crate) fn files() -> TreeList {
    TreeList::new("files").items([
        TreeListItem::new("src", "src").expanded(true).items([
            TreeListItem::new("components", "components")
                .items([
                    TreeListItem::new("button", "button.rs"),
                    TreeListItem::new("list", "list.rs"),
                ])
                .expanded(true),
            TreeListItem::new("lib", "lib.rs"),
        ]),
        TreeListItem::new("tests", "tests").item(TreeListItem::new("ui", "ui.rs")),
        TreeListItem::new("readme", "README.md"),
    ])
}

/// Lets a palette take or give back focus, which takes a frame after it
/// draws.
pub(crate) fn settle_palette(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
    }
}

pub(crate) fn type_text(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_input(text);
    settle_palette(cx);
}

/// The names of the commands listed, from the top.
pub(crate) fn commands(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| {
        window
            .find_all_by_role(Role::ListBoxOption)
            .iter()
            .map(|row| row.label().unwrap_or_default().to_owned())
            .collect()
    })
}

pub(crate) fn announces(cx: &mut VisualTestContext, text: &str) -> bool {
    accessibility_nodes(cx)
        .iter()
        .any(|(label, _)| label.contains(text))
}

/// A search that answers with its query after `delay` milliseconds, a
/// shorter one the longer the query.
pub(crate) fn slow_search(delay: u64) -> SearchSource {
    SearchSource::search(move |query, _, cx| {
        let query = query.to_owned();
        if query.is_empty() {
            return gpui_asterism::Task::ready(vec![
                SearchableItem::new("alpha", "Alpha"),
                SearchableItem::new("beta", "Beta"),
            ]);
        }
        let timer = cx
            .background_executor()
            .timer(Duration::from_millis(delay / query.len() as u64));
        cx.background_spawn(async move {
            timer.await;
            vec![SearchableItem::new(query.clone(), format!("Found {query}"))]
        })
    })
}

/// A typeahead's value, and what it reported.
#[derive(Clone, Default)]
pub(crate) struct TypeaheadLog {
    pub(crate) value: Rc<RefCell<Option<SearchableItem>>>,
    /// Each value, query and opening, in order.
    pub(crate) events: Rc<RefCell<Vec<String>>>,
}

impl TypeaheadLog {
    pub(crate) fn with(label: &str) -> Self {
        let log = Self::default();
        *log.value.borrow_mut() = Some(SearchableItem::new(label.to_lowercase(), label.to_owned()));
        log
    }

    pub(crate) fn take(&self) -> Vec<String> {
        self.events.take()
    }

    pub(crate) fn label(&self) -> Option<String> {
        self.value
            .borrow()
            .as_ref()
            .map(|value| value.label().to_string())
    }
}

/// The field at the window's top-left corner, its frame from y 24 to 56, over
/// a button.
pub(crate) fn mount_typeahead<'a>(
    cx: &'a mut TestAppContext,
    log: &TypeaheadLog,
    source: impl Into<SearchSource> + Clone + 'static,
    configure: impl Fn(Typeahead) -> Typeahead + 'static,
) -> &'a mut VisualTestContext {
    let log = log.clone();
    let cx = mount_in_root(cx, move || {
        let (store, values) = (log.value.clone(), log.events.clone());
        let (queries, opens) = (log.events.clone(), log.events.clone());
        let field = Typeahead::new("assignee", "Assignee", source.clone())
            .width(px(260.0))
            .value(log.value.borrow().clone())
            .on_change(move |value, _, _| {
                let label = value.as_ref().map_or("none", |value| value.label());
                values.borrow_mut().push(format!("value: {label}"));
                store.borrow_mut().clone_from(value);
            })
            .on_change_query(move |query, _, _| {
                queries.borrow_mut().push(format!("query: {query}"));
            })
            .on_open_change(move |open, _, _| opens.borrow_mut().push(format!("open: {open}")));
        div()
            .child(configure(field))
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    settle_palette(cx);
    cx
}

pub(crate) fn team() -> Vec<SearchableItem> {
    vec![
        SearchableItem::new("ada", "Ada"),
        SearchableItem::new("alan", "Alan"),
        SearchableItem::new("grace", "Grace"),
        SearchableItem::new("barbara", "Barbara").keywords(["alias"]),
    ]
}

/// Types, and waits for the search's delay.
pub(crate) fn search_for(cx: &mut VisualTestContext, text: &str) {
    type_text(cx, text);
    wait(cx, 150);
    settle_palette(cx);
}

/// Presses the left button at `from`, moves to `to` and lets go.
pub(crate) fn drag(cx: &mut VisualTestContext, from: (f32, f32), to: (f32, f32)) {
    let at = |(x, y)| point(px(x), px(y));
    cx.simulate_mouse_down(at(from), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(at(to), Some(MouseButton::Left), Modifiers::default());
    cx.simulate_mouse_up(at(to), MouseButton::Left, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

pub(crate) fn selected(cx: &mut VisualTestContext) -> String {
    cx.update(gpui_asterism::base::TextSelection::selected_text)
}

/// A view whose components report to it with `cx.listener`.
pub(crate) struct Listening {
    pub(crate) heard: Vec<String>,
}

impl Render for Listening {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .child(
                NumberInput::new("quantity", "Quantity")
                    .width(px(240.0))
                    .value(Some(5.0))
                    .on_focus(cx.listener(|this, (), _, _| this.heard.push("focus".into())))
                    .on_blur(cx.listener(|this, (), _, _| this.heard.push("blur".into())))
                    .on_enter(cx.listener(|this, value: &Option<f64>, _, _| {
                        this.heard.push(format!("enter {value:?}"));
                    })),
            )
            .child(
                gpui_asterism::ChatMessageList::new("log").on_scroll_to_top(cx.processor(
                    |this, (), _, _| {
                        this.heard.push("top".into());
                        gpui::Task::ready(())
                    },
                )),
            )
    }
}

pub(crate) fn january(day: i8) -> Date {
    Date::constant(2026, 1, day)
}

/// The accessible name of the button with focus.
pub(crate) fn focused_button(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, _| {
        window
            .find_all_by_role(Role::Button)
            .iter()
            .find(|button| button.focused() == Some(true))
            .map(|button| button.label().unwrap().to_string())
    })
}

pub(crate) fn center_of(cx: &mut VisualTestContext, label: &str) -> (f32, f32) {
    let center = cx.update(|window, _| window.find_by_label(label).bounds().center());
    (center.x.into(), center.y.into())
}

pub(crate) fn click_label(cx: &mut VisualTestContext, label: &str) {
    let (x, y) = center_of(cx, label);
    click(cx, x, y);
    settle(cx);
}

/// The names of the months shown.
pub(crate) fn shown_months(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| {
        window
            .find_all_by_role(Role::Grid)
            .iter()
            .map(|grid| grid.label().unwrap().to_string())
            .collect()
    })
}

/// The date or time field's text, and whether it has focus. A field with a
/// calendar is a combo box.
pub(crate) fn date_text(cx: &mut VisualTestContext) -> (String, bool) {
    cx.update(|window, _| {
        let mut fields = window.find_all_by_role(Role::ComboBox);
        fields.extend(window.find_all_by_role(Role::TextInput));
        let text = fields.remove(0);
        let value = text.value().unwrap_or_default().to_owned();
        (value, text.focused() == Some(true))
    })
}

pub(crate) fn date_calendar_shown(cx: &mut VisualTestContext) -> bool {
    settle(cx);
    !shown_months(cx).is_empty()
}

pub(crate) fn type_date(cx: &mut VisualTestContext, text: &str) {
    for character in text.chars() {
        cx.simulate_input(&character.to_string());
        settle(cx);
    }
}

/// What a time field under test holds, and what it reported.
#[derive(Clone, Default)]
pub(crate) struct Start {
    pub(crate) value: Rc<Cell<Option<Time>>>,
    pub(crate) reported: Rc<RefCell<Vec<Option<Time>>>>,
    pub(crate) errors: Rc<RefCell<Vec<Option<&'static str>>>>,
}

pub(crate) fn at(hour: i8, minute: i8) -> Time {
    Time::constant(hour, minute, 0, 0)
}

/// Whether a live region says `text`. A row of the list named so does not
/// count.
pub(crate) fn says(cx: &mut VisualTestContext, text: &str) -> bool {
    announced(cx).iter().any(|(said, _)| said == text)
}

/// The accessible name of whatever has focus.
pub(crate) fn focused_node(cx: &mut VisualTestContext) -> Option<String> {
    accessibility_tree(cx);
    let json = cx.update(|window, _| window.debug_a11y_tree_json());
    let tree: serde_json::Value = serde_json::from_str(&json.unwrap()).unwrap();
    let node = &tree["nodes"][tree["gpui_focus"].as_str()?]["aria"];
    node["label"].as_str().map(ToOwned::to_owned)
}

/// What the accessibility tree says of its nodes with `role`.
pub(crate) fn nodes_with_role(cx: &mut VisualTestContext, role: &str) -> Vec<serde_json::Value> {
    accessibility_tree(cx)
        .as_object()
        .unwrap()
        .values()
        .map(|node| node["aria"].clone())
        .filter(|aria| aria["role"] == role)
        .collect()
}
