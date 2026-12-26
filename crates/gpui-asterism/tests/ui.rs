//! Headless interaction tests: real GPUI windows, simulated input.

// GPUI's test macro expands to `gpui::` paths.
extern crate gpui_kit as gpui;

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    path::PathBuf,
    rc::Rc,
    time::Duration,
};

use gpui_asterism::{
    ActiveTheme as _, AlertDialog, AnyElement, AppContext as _, AppShell, AsterismStyled as _,
    Avatar, AvatarGroup, AvatarGroupOverflow, AvatarSize, AvatarStatusDot, AvatarStatusDotVariant,
    Badge, BadgeVariant, Banner, BannerStatus, BreadcrumbItem, Breadcrumbs, Button, ButtonGroup,
    ButtonVariant, Card, CardVariant, Checkbox, CheckboxList, CheckboxListItem, Citation,
    CitationVariant, ClickableCard, ClipboardItem, CodeBlock, Collapsible, CollapsibleGroup,
    CollapsibleGroupType, ColorExt as _, ColumnWidth, CommandPalette, CommandPaletteEmpty,
    CommentPin, CommentUser, ContainScroll as _, Context, ContextMenu, ContextMenuItem,
    ControlSize, Dialog, DialogHeader, DialogPosition, DialogPurpose, Divider, DividerVariant,
    Drawer, DrawerHeader, DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuDivider,
    DropdownMenuItem, DropdownMenuItemVariant, DropdownMenuRadioGroup, DropdownMenuRadioItem,
    DropdownMenuSubMenu, DropdownMenuSubMenuPresentation, ElementSize, Elevation, EmptyState,
    EnterKeyHint, ExternalPaths, FieldStatus, FieldStatusPlacement, FieldStatusVariant,
    FileDropEvent, FileInput, FileInputMode, FormLayout, FormLayoutDirection, Grid, GridColumns,
    Heading, HoverCard, IconButton, InfoTip, InputGroup, InputGroupText, InputStatus,
    InputStatusType, InteractiveElement as _, IntoElement, ItemAlign, Kbd, KeyDownEvent,
    KeyUpEvent, Keystroke, Layout, LayoutContent, LayoutFooter, LayoutHeader, LayoutPanel, Link,
    List, ListDensity, ListItem, ListStyle, Markdown, MarkdownSource, MetadataList,
    MetadataListItem, MobileNav, MobileNavToggle, Modifiers, MoreMenu, MouseButton, MultiSelector,
    NavHeadingMenu, NavHeadingMenuItem, NavIcon, NumberInput, Outline, OutlineItem, OverflowList,
    Overlay, OverlayShowOn, Pagination, PaginationVariant, ParentElement as _, Popover,
    ProgressBar, ProgressBarVariant, RadioList, RadioListItem, Render, Reorderable, Resizable,
    ResizableState, ResizeHandle, Role, ScrollDelta, ScrollEvent, ScrollHandle, ScrollableArea,
    SearchSource, SearchableItem, SegmentedControl, SegmentedControlItem, SegmentedControlLayout,
    SelectableCard, SelectableCardGroup, SelectableCardGroupType, Selector, SelectorEntry,
    SelectorOption, SharedString, SideNav, SideNavCollapseButton, SideNavHeading, SideNavItem,
    SideNavSection, Skeleton, Slider, SliderMark, SliderValue, SliderValueDisplay, SpacingStep,
    Spinner, SpinnerShade, SpinnerSize, StackItem, StatefulInteractiveElement as _, StatusDot,
    StatusDotVariant, Step, Stepper, Styled as _, Switch, SwitchLabelPosition, SwitchLabelSpacing,
    Tab, TabList, TabListEdge, TabListOverflow, TabMenu, TabMenuOption, Table, TableCell,
    TableColumn, TableDensity, TableDividers, TableFilter, TableFilterValue, TableFilterVariant,
    TableLoadTrigger, TablePagination, TablePaginationPosition, TableRow, TableRowStatus,
    TableSelectionToolbar, TableSortEntry, TableTextOverflow, TestAppContext, Text, TextArea,
    TextInput, TextRole, Theme, Thumbnail, ThumbnailShowRemoveOn, Timer, TimerFormat, Timestamp,
    TimestampFormat, TimestampTooltipEntry, TimestampTooltipFormat, ToggleButton,
    ToggleButtonGroup, ToggleButtonGroupType, Token, Tokenizer, TokenizerOverflowBehavior, Toolbar,
    Tooltip, TopNav, TopNavHeading, TopNavItem, TopNavMegaMenu, TopNavMegaMenuFeaturedCard,
    TopNavMegaMenuItem, TopNavMenu, TopNavMenuItem, TreeList, TreeListItem, Typeahead, VStack,
    VisualTestContext, Window,
    base::Root,
    div, paginate, point,
    prelude::FluentBuilder as _,
    px,
    tokens::{self, Color, Mode, TokenValue, custom::ThemeBuilder, themes},
};
use gpui_asterism::{
    Calendar, CalendarHandle, CalendarValue, Date, DateInput, DateRange, DateRangeInput,
    DateRangePreset, DateTime, DateTimeInput, EntryErrorBehavior, Time, TimeInput,
    ToastCollisionBehavior, ToastDismissReason, ToastOptions, ToastType, ToastViewport, Weekday,
    show_toast, test::TestQueryExt as _,
};

/// One control at the window's top-left corner.
struct Harness {
    build: Box<dyn Fn() -> AnyElement>,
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

fn mount(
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
fn mount_in_root(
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

fn press(cx: &mut VisualTestContext, key: &str) {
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

fn click(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_click(point(px(x), px(y)), Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn button_clicks_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            Button::new("save", "Save")
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    assert_eq!(clicks.get(), 1);

    press(cx, "space");
    press(cx, "enter");
    assert_eq!(clicks.get(), 3);
}

#[gpui::test]
fn disabled_button_ignores_clicks(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            Button::new("save", "Save")
                .disabled(true)
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    press(cx, "space");
    assert_eq!(clicks.get(), 0);
}

#[gpui::test]
fn a_loading_button_ignores_activation_and_shows_a_spinner(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let loading = Rc::new(Cell::new(true));
    let cx = mount(cx, {
        let (clicks, loading) = (clicks.clone(), loading.clone());
        move || {
            let clicks = clicks.clone();
            Button::new("save", "Save")
                .loading(loading.get())
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element()
        }
    });
    let rings = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            (window.rendered_scene().paths.len(), turning_arcs(window))
        })
    };
    // The spinner's track and arc.
    assert_eq!(rings(cx), (1, 1));

    click(cx, 10.0, 10.0);
    press(cx, "space");
    assert_eq!(clicks.get(), 0, "a busy button does not activate");

    loading.set(false);
    assert_eq!(rings(cx), (0, 0));
    click(cx, 10.0, 10.0);
    assert_eq!(clicks.get(), 1);
}

/// How many arcs the window turns in the scene it last drew.
fn turning_arcs(window: &Window) -> usize {
    window
        .rendered_scene()
        .monochrome_sprites
        .iter()
        .filter(|sprite| sprite.animation != gpui::SpriteAnimationId::NONE)
        .count()
}

/// The bounds of each path the window last drew.
fn path_bounds(window: &Window) -> Vec<gpui::Bounds<gpui::ScaledPixels>> {
    let paths = &window.rendered_scene().paths;
    paths
        .iter()
        .filter_map(|path| {
            let (mut paints, mut curves, mut tiles) = (Vec::new(), Vec::new(), Vec::new());
            path.append_to(&mut paints, &mut curves, &mut tiles);
            paints.first().map(|paint| paint.bounds)
        })
        .collect()
}

#[gpui::test]
fn a_spinner_turns_without_redrawing_its_view(cx: &mut TestAppContext) {
    let renders = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let renders = renders.clone();
        move || {
            renders.set(renders.get() + 1);
            Spinner::new("loading").into_any_element()
        }
    });
    let frame = |cx: &mut VisualTestContext| {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
    };
    assert_eq!(cx.update(|window, _| turning_arcs(window)), 1);
    let before = renders.get();
    for _ in 0..5 {
        frame(cx);
    }
    assert_eq!(renders.get(), before, "the window alone turns the arc");

    // Reduced motion slows the ring down but never stops it.
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.run_until_parked();
    let arc = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            assert_eq!(turning_arcs(window), 0);
            let paths = path_bounds(window);
            assert_eq!(paths.len(), 2);
            paths[1]
        })
    };
    let (before, still) = (renders.get(), arc(cx));
    frame(cx);
    assert!(renders.get() > before, "its view redraws it");
    assert_ne!(arc(cx), still, "the arc turned");
}

#[gpui::test]
fn a_spinner_turns_around_the_center_of_its_track(cx: &mut TestAppContext) {
    // Off whole pixels, where GPUI moves what it paints onto them.
    let cx = mount(cx, || {
        div()
            .pt(px(10.3))
            .pl(px(5.6))
            .child(Spinner::new("loading"))
            .into_any_element()
    });
    cx.update(|window, _| {
        let scene = window.rendered_scene();
        let arc = scene
            .monochrome_sprites
            .iter()
            .find(|sprite| sprite.animation != gpui::SpriteAnimationId::NONE)
            .expect("the arc");
        let (arc, track) = (arc.bounds.center(), path_bounds(window)[0].center());
        assert!((arc.x.0 - track.x.0).abs() < 0.05, "{arc:?} {track:?}");
        assert!((arc.y.0 - track.y.0).abs() < 0.05, "{arc:?} {track:?}");
    });
}

#[gpui::test]
fn a_click_action_loads_until_it_finishes(cx: &mut TestAppContext) {
    let runs = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let runs = runs.clone();
        move || {
            let runs = runs.clone();
            Button::new("save", "Save")
                .click_action(move |_, window, cx| {
                    runs.set(runs.get() + 1);
                    let timer = cx
                        .background_executor()
                        .timer(std::time::Duration::from_millis(1000));
                    window.spawn(cx, async move |_| timer.await)
                })
                .into_any_element()
        }
    });
    let spinner = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            !window.rendered_scene().paths.is_empty()
        })
    };
    click(cx, 10.0, 10.0);
    assert_eq!(runs.get(), 1);
    // The spinner waits `--duration-medium-min`, so a quick action shows none.
    wait(cx, 50);
    assert!(!spinner(cx), "the spinner is held back");
    wait(cx, 400);
    assert!(spinner(cx), "then it shows");
    // A fire-once action ignores presses while it runs.
    click(cx, 10.0, 10.0);
    press(cx, "space");
    assert_eq!(runs.get(), 1);
    wait(cx, 1000);
    assert!(!spinner(cx), "done, it stops loading");
    click(cx, 10.0, 10.0);
    assert_eq!(runs.get(), 2);
}

#[gpui::test]
fn an_interruptible_button_takes_presses_while_loading(cx: &mut TestAppContext) {
    let runs = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let runs = runs.clone();
        move || {
            let runs = runs.clone();
            Button::new("toggle", "Toggle")
                .interruptible(true)
                .click_action(move |_, window, cx| {
                    runs.set(runs.get() + 1);
                    let timer = cx
                        .background_executor()
                        .timer(std::time::Duration::from_millis(1000));
                    window.spawn(cx, async move |_| timer.await)
                })
                .into_any_element()
        }
    });
    click(cx, 10.0, 10.0);
    wait(cx, 500);
    click(cx, 10.0, 10.0);
    assert_eq!(runs.get(), 2);
}

#[gpui::test]
fn icon_button_clicks_like_a_button(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            IconButton::new("add", "Add", "+")
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    press(cx, "enter");
    assert_eq!(clicks.get(), 2);
}

#[gpui::test]
fn a_button_tooltip_shows_on_hover_and_keyboard_focus(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        Button::new("save", "Save")
            .tooltip("Saves the draft")
            .into_any_element()
    });
    assert!(tooltip_surface(cx).is_none());
    hover(cx, 10.0, 10.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the pointer rested on it");
    hover(cx, 290.0, 290.0);
    wait(cx, 150);
    assert!(tooltip_surface(cx).is_none(), "the pointer left");

    activate(cx);
    press(cx, "tab");
    // Well under the hover delay: it is fading in.
    wait(cx, 50);
    assert!(
        tooltip_surface(cx).is_some(),
        "keyboard focus shows it at once"
    );
}

#[gpui::test]
fn a_link_button_opens_its_href_unless_disabled(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let disabled = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let (clicks, disabled) = (clicks.clone(), disabled.clone());
        move || {
            let clicks = clicks.clone();
            let page = if disabled.get() { "other" } else { "docs" };
            Button::new("docs", "Docs")
                .href(format!("https://example.com/{page}"))
                .disabled(disabled.get())
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    assert_eq!(clicks.get(), 1, "its own handler runs too");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));

    disabled.set(true);
    click(cx, 10.0, 10.0);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/docs"),
        "a disabled one opens nothing"
    );
}

#[gpui::test]
fn avatar_clicks_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            Avatar::new("jane")
                .name("Jane Doe")
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    assert_eq!(clicks.get(), 1);
    press(cx, "space");
    press(cx, "enter");
    assert_eq!(clicks.get(), 3);
}

#[gpui::test]
fn a_text_wraps_around_its_links(cx: &mut TestAppContext) {
    let width = Rc::new(Cell::new(290.0));
    let cx = mount(cx, {
        let width = width.clone();
        move || {
            div()
                .w(px(width.get()))
                .child(
                    Text::new("See ")
                        .link(Link::new("terms", "Terms").href("https://example.com/terms"))
                        .text(" and ")
                        .link(Link::new("privacy", "Privacy").href("https://example.com/privacy"))
                        .text("."),
                )
                // Two such texts do not get in each other's way.
                .child(Text::new("Or ").link(Link::new("help", "Help")))
                .into_any_element()
        }
    });
    let (terms, privacy) = (center_of(cx, "Terms"), center_of(cx, "Privacy"));
    assert_eq!(terms.1, privacy.1, "on one line where there is room");
    click(cx, terms.0, terms.1);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/terms")
    );
    let labels = nodes_with_role(cx, "Label");
    assert!(
        labels
            .iter()
            .any(|node| node["value"] == "See Terms and Privacy."),
        "read as one sentence: {labels:?}"
    );

    width.set(100.0);
    settle(cx);
    let (terms, privacy) = (center_of(cx, "Terms"), center_of(cx, "Privacy"));
    assert!(privacy.1 > terms.1, "the second link wraps");
    click(cx, privacy.0, privacy.1);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/privacy")
    );
}

#[gpui::test]
fn a_link_avatar_opens_its_href(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        Avatar::new("jane")
            .name("Jane Doe")
            .href("https://example.com/jane")
            .into_any_element()
    });

    click(cx, 10.0, 10.0);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/jane"));
}

#[gpui::test]
fn an_avatar_shows_its_name_on_hover_and_keyboard_focus(cx: &mut TestAppContext) {
    let tooltip = Rc::new(Cell::new(true));
    let cx = mount_in_root(cx, {
        let tooltip = tooltip.clone();
        move || {
            Avatar::new("jane")
                .name("Jane Doe")
                .has_tooltip(tooltip.get())
                .into_any_element()
        }
    });
    hover(cx, 10.0, 10.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the pointer rested on it");
    hover(cx, 290.0, 290.0);
    wait(cx, 150);
    assert!(tooltip_surface(cx).is_none(), "the pointer left");

    activate(cx);
    press(cx, "tab");
    wait(cx, 50);
    assert!(tooltip_surface(cx).is_some(), "keyboard focus shows it");
    assert!(!focus_ring_quads(cx).is_empty(), "with a focus ring");

    tooltip.set(false);
    press(cx, "escape");
    hover(cx, 10.0, 10.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_none(), "without a tooltip");
}

#[gpui::test]
fn an_avatar_group_sizes_and_overlaps_its_faces(cx: &mut TestAppContext) {
    let clicked = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let clicked = clicked.clone();
        move || {
            let clicked = clicked.clone();
            AvatarGroup::new("team")
                .size(AvatarSize::Lg)
                .child(Avatar::new("ada").name("Ada Lovelace").size(AvatarSize::Xl))
                .child(Avatar::new("grace").name("Grace Hopper"))
                .overflow(
                    AvatarGroupOverflow::new("more", 4912)
                        .on_click(move |_, _, _| clicked.set(true)),
                )
                .into_any_element()
        }
    });
    let rings = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let surface = cx.tokens().color.background_surface.hsla();
        let scale = window.scale_factor();
        let mut rings: Vec<(f32, f32, f32)> = window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.border_color == surface && q.border_widths.left.0 > 0.0)
            .map(|q| {
                (
                    q.bounds.origin.x.0 / scale,
                    q.bounds.size.width.0 / scale,
                    q.bounds.size.height.0 / scale,
                )
            })
            .collect();
        rings.sort_by(|a, b| a.0.total_cmp(&b.0));
        // A bordered quad may be painted in pieces with the same bounds.
        rings.dedup();
        rings
    });
    // Two 48px faces and the overflow, each in a 2px ring, overlapping by 12.
    assert_eq!(rings.len(), 3, "{rings:?}");
    for (_, _, height) in &rings {
        assert_eq!(*height, 52.0, "the group's size wins: {rings:?}");
    }
    assert_eq!(rings[0].1, 52.0);
    assert_eq!(rings[1].0 - rings[0].0, 40.0, "faces overlap by a quarter");
    assert_eq!(rings[2].0 - rings[1].0, 40.0);
    assert!(
        rings[2].1 > 52.0,
        "a long count grows into a pill: {rings:?}"
    );

    let x = rings[2].0 + rings[2].1 / 2.0;
    click(cx, x, 26.0);
    assert!(clicked.get(), "the overflow is a button");
}
#[gpui::test]
fn an_interactive_avatar_group_moves_focus_with_the_arrow_keys(cx: &mut TestAppContext) {
    let clicks = Rc::new(RefCell::new(Vec::<&str>::new()));
    let cx = mount_in_root(cx, {
        let clicks = clicks.clone();
        move || {
            let click = |name: &'static str| {
                let clicks = clicks.clone();
                move |_: &gpui::ClickEvent, _: &mut Window, _: &mut gpui::App| {
                    clicks.borrow_mut().push(name)
                }
            };
            AvatarGroup::new("team")
                .child(
                    Avatar::new("ada")
                        .name("Ada Lovelace")
                        .on_click(click("ada")),
                )
                .child(
                    Avatar::new("grace")
                        .name("Grace Hopper")
                        .on_click(click("grace")),
                )
                .overflow(AvatarGroupOverflow::new("more", 3).on_click(click("more")))
                .into_any_element()
        }
    });
    activate(cx);
    press(cx, "tab");
    wait(cx, 50);
    assert!(
        tooltip_surface(cx).is_some(),
        "keyboard focus shows the name"
    );
    press(cx, "enter");
    press(cx, "right");
    press(cx, "enter");
    press(cx, "right");
    press(cx, "enter");
    press(cx, "right");
    press(cx, "enter");
    assert_eq!(
        *clicks.borrow(),
        ["ada", "grace", "more", "ada"],
        "arrows wrap"
    );
}
#[gpui::test]
fn toolbar_arrows_move_across_its_lanes(cx: &mut TestAppContext) {
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let clicks = clicks.clone();
        move || {
            let button = |name: &'static str| {
                let clicks = clicks.clone();
                Button::new(name, name)
                    .variant(ButtonVariant::Ghost)
                    .on_click(move |_, _, _| clicks.borrow_mut().push(name))
            };
            Toolbar::new("editing", "Editing")
                .start(button("cut"))
                .start(button("copy"))
                .end(button("save"))
                .into_any_element()
        }
    });
    press(cx, "tab");
    for key in ["right", "right", "right", "left"] {
        press(cx, "enter");
        press(cx, key);
    }
    press(cx, "enter");
    assert_eq!(
        *clicks.borrow(),
        ["cut", "copy", "save", "cut", "save"],
        "arrows cross from the start lane to the end lane and wrap"
    );
}

/// The name of the button, field or segment that has focus.
fn focused_label(cx: &mut VisualTestContext) -> Option<String> {
    [Role::Button, Role::TextInput, Role::RadioButton]
        .into_iter()
        .find_map(|role| focused_of(cx, role))
}

/// A toolbar between two buttons, holding buttons, a button group, a text
/// field and a segmented control.
#[gpui::test]
fn a_toolbar_is_one_tab_stop(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .child(Button::new("before", "Before"))
            .child(
                Toolbar::new("tools", "Tools")
                    .start(Button::new("cut", "Cut"))
                    .start(Button::new("copy", "Copy"))
                    .start(
                        ButtonGroup::new("history", "History")
                            .child(Button::new("undo", "Undo"))
                            .child(Button::new("redo", "Redo")),
                    )
                    .start(TextInput::new("find", "Find").label_hidden(true))
                    .start(
                        SegmentedControl::new("view", "View")
                            .value("list")
                            .item(SegmentedControlItem::new("list", "List"))
                            .item(SegmentedControlItem::new("grid", "Grid"))
                            .on_change(|_, _, _| {}),
                    )
                    .end(Button::new("save", "Save")),
            )
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    let mut go = |keys: &[&str], to: &str, why: &str| {
        for key in keys {
            press_settled(cx, key);
        }
        assert_eq!(focused_label(cx).as_deref(), Some(to), "{why}");
    };
    go(&["tab"], "Before", "the first stop of the window");
    go(&["tab"], "Cut", "Tab enters at the first item");
    go(&["tab"], "After", "and leaves from there");
    go(
        &["shift-tab"],
        "Cut",
        "entered backward, the same item has it",
    );
    go(&["right"], "Copy", "arrows move inside");
    go(&["shift-tab"], "Before", "Shift-Tab leaves");
    go(&["tab"], "Copy", "the item that had focus gets it back");
    go(&["end"], "Save", "End goes to the last item");
    go(&["home"], "Cut", "and Home to the first");
    go(&["left", "tab"], "After", "the last item leaves too");
    go(
        &["shift-tab", "home", "right", "right"],
        "Undo",
        "into a group",
    );
    go(&["right"], "Redo", "whose arrows stay in it");
    go(&["tab"], "Find", "so Tab goes on in the toolbar");
    go(&["tab"], "List", "a field's arrows move its caret");
    go(&["tab"], "Save", "a control's own arrows choose in it");
    go(&["tab"], "After", "and the last item leaves");
    go(&["tab"], "Before", "around the window's end");

    cx.update(|window, cx| {
        gpui::base::LayoutDirection::Rtl.set_global(cx);
        window.refresh();
    });
    settle(cx);
    let mut go = |keys: &[&str], to: &str| {
        for key in keys {
            press_settled(cx, key);
        }
        assert_eq!(focused_label(cx).as_deref(), Some(to), "right to left");
    };
    go(&["tab", "home"], "Cut");
    go(&["left"], "Copy");
    go(&["tab"], "After");
}

/// A menu's keys stay its own while it is open from a toolbar.
#[gpui::test]
fn a_menu_opened_from_a_toolbar_keeps_its_keys(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .child(
                Toolbar::new("tools", "Tools")
                    .start(Button::new("cut", "Cut"))
                    .start(
                        Popover::new("more", Button::new("open", "Open"))
                            .has_close_button(false)
                            .content(
                                div()
                                    .child(Button::new("one", "One"))
                                    .child(Button::new("two", "Two")),
                            ),
                    ),
            )
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    for key in ["tab", "right", "enter"] {
        press_settled(cx, key);
        settle(cx);
    }
    settle(cx);
    let mut go = |keys: &[&str], to: &str, why: &str| {
        for key in keys {
            press_settled(cx, key);
            settle(cx);
        }
        assert_eq!(focused_label(cx).as_deref(), Some(to), "{why}");
    };
    go(&[], "One", "the popover takes focus");
    go(&["tab"], "Two", "Tab moves in it");
    go(&["tab"], "One", "and stays in it");
    go(
        &["right"],
        "One",
        "arrows do not take it back to the toolbar",
    );
    go(&["end"], "One", "nor does End");
    go(&["escape"], "Open", "closing it returns to its button");
    go(&["tab"], "After", "which is an item of the toolbar again");
}

#[gpui::test]
fn button_group_arrows_move_between_its_buttons(cx: &mut TestAppContext) {
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let clicks = clicks.clone();
        move || {
            let button = |name: &'static str| {
                let clicks = clicks.clone();
                Button::new(name, name).on_click(move |_, _, _| clicks.borrow_mut().push(name))
            };
            div()
                .flex()
                .gap_2()
                .child(
                    ButtonGroup::new("clipboard", "Clipboard")
                        .child(button("copy"))
                        .child(button("cut").tooltip("Cut the selection"))
                        .child(button("paste")),
                )
                .child(
                    ButtonGroup::new("history", "History")
                        .orientation(gpui::Axis::Vertical)
                        .child(button("undo"))
                        .child(button("redo")),
                )
                .into_any_element()
        }
    });
    press(cx, "tab");
    for key in ["right", "right", "right", "left"] {
        press(cx, "enter");
        press(cx, key);
    }
    press(cx, "enter");
    assert_eq!(
        *clicks.borrow(),
        ["copy", "cut", "paste", "copy", "paste"],
        "arrows move along a horizontal group, through a tooltip's button, and wrap"
    );
    clicks.borrow_mut().clear();
    press(cx, "tab");
    press(cx, "enter");
    press(cx, "down");
    press(cx, "enter");
    press(cx, "up");
    press(cx, "enter");
    assert_eq!(
        *clicks.borrow(),
        ["undo", "redo", "undo"],
        "up and down move along a vertical group"
    );
}

#[gpui::test]
fn a_disabled_button_group_disables_its_buttons(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let disabled = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let (clicks, disabled) = (clicks.clone(), disabled.clone());
        move || {
            let button = |name: &'static str| {
                let clicks = clicks.clone();
                Button::new(name, name).on_click(move |_, _, _| clicks.set(clicks.get() + 1))
            };
            ButtonGroup::new("clipboard", "Clipboard")
                .disabled(disabled.get())
                .child(button("copy"))
                .child(button("paste"))
                .into_any_element()
        }
    });
    click(cx, 10.0, 16.0);
    assert_eq!(
        clicks.get(),
        1,
        "a member of an enabled group takes a press"
    );
    disabled.set(true);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    click(cx, 10.0, 16.0);
    assert_eq!(
        clicks.get(),
        1,
        "a member of a disabled group takes no press"
    );
}

#[gpui::test]
fn a_toggle_button_reports_its_next_state(cx: &mut TestAppContext) {
    let pressed = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let pressed = pressed.clone();
        move || {
            let setter = pressed.clone();
            ToggleButton::new("bold", "Bold")
                .pressed(pressed.get())
                .on_change(move |next, _, _| setter.set(*next))
                .into_any_element()
        }
    });
    click(cx, 10.0, 16.0);
    assert!(pressed.get(), "a click presses it");
    click(cx, 10.0, 16.0);
    assert!(!pressed.get(), "a second click releases it");
    press(cx, "tab");
    press(cx, "space");
    assert!(pressed.get(), "Space toggles it too");
}

#[gpui::test]
fn a_toggle_button_shows_its_next_state_while_its_action_runs(cx: &mut TestAppContext) {
    let reported = Rc::new(RefCell::new(Vec::new()));
    let actions = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, {
        let (reported, actions) = (reported.clone(), actions.clone());
        move || {
            let (reported, actions) = (reported.clone(), actions.clone());
            // The owner never commits the state, so only the optimistic
            // state can change what the next click asks for.
            ToggleButton::new("favorite", "Favorite")
                .on_change(move |next, _, _| reported.borrow_mut().push(*next))
                .pressed_change_action(move |next, _, cx| {
                    actions.borrow_mut().push(next);
                    cx.background_executor().timer(Duration::from_secs(1))
                })
                .into_any_element()
        }
    });
    click(cx, 10.0, 16.0);
    click(cx, 10.0, 16.0);
    assert_eq!(
        *reported.borrow(),
        [true, false],
        "a click while the action runs reverses the shown state"
    );
    assert_eq!(*actions.borrow(), [true, false]);
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    click(cx, 10.0, 16.0);
    assert_eq!(
        reported.borrow().last(),
        Some(&true),
        "once the actions settle it shows the owner's state again"
    );
}

#[gpui::test]
fn a_toggle_button_group_selects_one_or_several(cx: &mut TestAppContext) {
    let multiple = Rc::new(Cell::new(false));
    let value: Rc<RefCell<Vec<SharedString>>> = Rc::new(RefCell::new(Vec::new()));
    let disabled = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let (multiple, value, disabled) = (multiple.clone(), value.clone(), disabled.clone());
        move || {
            let toggle = |name: &'static str| {
                ToggleButton::new(name, name)
                    .icon(name)
                    .icon_only(true)
                    .value(name)
            };
            let setter = value.clone();
            ToggleButtonGroup::new("format", "Formatting")
                .kind(if multiple.get() {
                    ToggleButtonGroupType::Multiple
                } else {
                    ToggleButtonGroupType::Single
                })
                .value(value.borrow().clone())
                .on_change(move |next, _, _| *setter.borrow_mut() = next.to_vec())
                .disabled(disabled.get())
                .child(toggle("a"))
                .child(toggle("b"))
                .into_any_element()
        }
    });
    // Icon-only toggles 32px square, 4px apart.
    let (a, b) = (16.0, 52.0);
    let values = |value: &Rc<RefCell<Vec<SharedString>>>| {
        value
            .borrow()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };
    click(cx, a, 16.0);
    assert_eq!(values(&value), ["a"]);
    click(cx, b, 16.0);
    assert_eq!(
        values(&value),
        ["b"],
        "a single group presses one at a time"
    );
    click(cx, b, 16.0);
    assert!(
        values(&value).is_empty(),
        "pressing the pressed one releases it"
    );

    multiple.set(true);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    click(cx, a, 16.0);
    click(cx, b, 16.0);
    assert_eq!(
        values(&value),
        ["a", "b"],
        "a multiple group presses several"
    );
    click(cx, a, 16.0);
    assert_eq!(values(&value), ["b"]);

    disabled.set(true);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    click(cx, a, 16.0);
    assert_eq!(values(&value), ["b"], "a disabled group takes no press");
}
#[gpui::test]
fn the_selection_toolbar_clears_and_hides_without_a_selection(cx: &mut TestAppContext) {
    let selected = Rc::new(Cell::new(3usize));
    let cx = mount_in_root(cx, {
        let selected = selected.clone();
        move || {
            div()
                .w(px(400.0))
                .child(
                    TableSelectionToolbar::new("bulk", selected.get())
                        .start(Button::new("archive", "Archive"))
                        .on_clear({
                            let selected = selected.clone();
                            move |_, _, _| selected.set(0)
                        }),
                )
                .into_any_element()
        }
    });
    let painted = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.rendered_scene().quads.len()
        })
    };
    let shown = painted(cx);
    // Tab reaches Archive, Right the clear button.
    press(cx, "tab");
    press(cx, "right");
    press(cx, "enter");
    assert_eq!(selected.get(), 0, "the clear button clears the selection");
    let hidden = painted(cx);
    assert!(
        hidden < shown,
        "nothing paints without a selection ({hidden} vs {shown})"
    );
}

#[gpui::test]
fn a_field_status_tucks_under_the_control_above_unless_detached(cx: &mut TestAppContext) {
    let variant = Rc::new(Cell::new(FieldStatusPlacement::Attached));
    let cx = mount(cx, {
        let variant = variant.clone();
        move || {
            div()
                .flex()
                .flex_col()
                .child(div().h(px(32.0)))
                .child(
                    FieldStatus::new(InputStatusType::Error, "This field is required")
                        .placement(variant.get()),
                )
                .into_any_element()
        }
    });
    // The status box: the only quads below the page's top edge.
    let status_box = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            // GPUI may paint the box in pieces with the same bounds; the
            // rounded ones carry its corners.
            window
                .rendered_scene()
                .quads
                .iter()
                .filter(|q| q.bounds.origin.y.0 > 0.0)
                .map(|q| {
                    (
                        q.bounds.origin.y.0 / scale,
                        q.corner_radii.top_left.0 / scale,
                        q.corner_radii.bottom_left.0 / scale,
                    )
                })
                .reduce(|a, b| (a.0, a.1.max(b.1), a.2.max(b.2)))
                .expect("a status box")
        })
    };
    let (overlap, gap, radius) = cx.update(|_, cx| {
        let t = cx.tokens();
        (t.space.s1_5, t.space.s1, t.radius.element)
    });
    assert!(radius > 0.0);
    // Attached, it reaches up behind the control, with only its lower
    // corners rounded; detached, it sits a step below, rounded all around.
    assert_eq!(status_box(cx), (32.0 - overlap, 0.0, radius));
    variant.set(FieldStatusPlacement::Detached);
    assert_eq!(status_box(cx), (32.0 + gap, radius, radius));
}
#[gpui::test]
fn a_citation_opens_a_safe_url_and_ignores_a_blocked_one(cx: &mut TestAppContext) {
    // Each chip is 20px tall: the blocked one on top, the safe one under it.
    let cx = mount(cx, || {
        div()
            .flex()
            .flex_col()
            .items_start()
            .child(
                Citation::new("blocked", 1)
                    .title("Blocked")
                    .url("javascript:alert(1)"),
            )
            .child(
                Citation::new("report", 2)
                    .title("Annual report")
                    .url("https://example.com/report"),
            )
            .into_any_element()
    });

    click(cx, 10.0, 10.0);
    assert_eq!(cx.opened_url(), None, "a blocked scheme leaves it inert");

    click(cx, 10.0, 30.0);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/report")
    );
}

#[gpui::test]
fn a_number_citation_opens_its_url_from_the_keyboard(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        Citation::new("report", 2)
            .title("Annual report")
            .url("https://example.com/report")
            .variant(CitationVariant::Number)
            .into_any_element()
    });
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/report")
    );
}

#[gpui::test]
fn a_breadcrumb_link_opens_its_url_but_the_current_page_does_not(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    // Each crumb is about 28px tall; "Home" starts the row, the current
    // page "Docs" (marked, with a URL it ignores) follows after "/".
    let cx = mount(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            Breadcrumbs::new("path")
                .child(
                    BreadcrumbItem::new("home", "Home")
                        .href("https://example.com/")
                        .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                )
                .child(
                    BreadcrumbItem::new("docs", "Docs")
                        .href("https://example.com/docs")
                        .current(true),
                )
                .into_any_element()
        }
    });

    click(cx, 10.0, 14.0);
    assert_eq!(clicks.get(), 1);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/"));

    click(cx, 70.0, 14.0);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/"),
        "the current page is not a link"
    );
    assert_eq!(clicks.get(), 1);
}

#[gpui::test]
fn a_breadcrumb_menu_opens_from_the_keyboard_and_runs_a_row(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::<&'static str>::new()));
    let cx = mount_in_root(cx, {
        let chosen = chosen.clone();
        move || {
            let row = |label: &'static str| {
                let chosen = chosen.clone();
                DropdownMenuItem::new(label)
                    .on_click(move |_, _, _| chosen.borrow_mut().push(label))
            };
            Breadcrumbs::new("path")
                .child(
                    BreadcrumbItem::new("projects", "Projects")
                        .href("https://example.com/ignored")
                        .menu([row("Alpha"), row("Beta")]),
                )
                .into_any_element()
        }
    });
    activate(cx);
    press(cx, "tab");
    // Enter opens the menu on its first row; Down then Enter runs the second.
    press_settled(cx, "enter");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*chosen.borrow(), ["Beta"]);
    assert_eq!(cx.opened_url(), None, "a menu item does not navigate");
}
#[gpui::test]
fn a_more_menu_opens_from_its_dots_and_runs_a_row(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::<&'static str>::new()));
    let opened = Rc::new(RefCell::new(Vec::<bool>::new()));
    let cx = mount_in_root(cx, {
        let (chosen, opened) = (chosen.clone(), opened.clone());
        move || {
            let row = |label: &'static str| {
                let chosen = chosen.clone();
                DropdownMenuItem::new(label)
                    .on_click(move |_, _, _| chosen.borrow_mut().push(label))
            };
            let opened = opened.clone();
            MoreMenu::new("more")
                .on_open_change(move |open, _, _| opened.borrow_mut().push(*open))
                .child(row("Rename"))
                .child(row("Remove"))
                .into_any_element()
        }
    });
    activate(cx);
    press(cx, "tab");
    press_settled(cx, "enter");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*chosen.borrow(), ["Remove"]);
    assert_eq!(opened.borrow().first(), Some(&true));
    assert_eq!(opened.borrow().last(), Some(&false));
}
/// Where the bordered boxes a form paints (its fields' frames) start.
fn form_frames(cx: &mut VisualTestContext) -> Vec<(f32, f32)> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let mut frames: Vec<(f32, f32)> = window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.border_widths.left.0 > 0.0)
            .map(|q| (q.bounds.origin.x.0 / scale, q.bounds.origin.y.0 / scale))
            .collect();
        frames.dedup();
        frames
    })
}

#[gpui::test]
fn a_horizontal_labels_form_lines_its_controls_up_past_the_widest_label(cx: &mut TestAppContext) {
    let direction = Rc::new(Cell::new(FormLayoutDirection::HorizontalLabels));
    let cx = mount(cx, {
        let direction = direction.clone();
        move || {
            FormLayout::new("form")
                .direction(direction.get())
                .child(TextInput::new("name", "Name"))
                .child(TextInput::new("address", "Mailing address"))
                .into_any_element()
        }
    });
    let frames = form_frames(cx);
    assert_eq!(frames.len(), 2, "{frames:?}");
    let (name, address) = (frames[0], frames[1]);
    assert_eq!(name.0, address.0, "one column for both controls");
    assert!(name.0 > 100.0, "past the longer label: {name:?}");
    assert!(address.1 > name.1);

    direction.set(FormLayoutDirection::Vertical);
    let frames = form_frames(cx);
    assert!(
        frames.iter().all(|f| f.0 == 0.0),
        "labels above: {frames:?}"
    );
}

#[gpui::test]
fn a_narrow_horizontal_labels_form_wraps_its_labels_before_it_narrows_an_input(
    cx: &mut TestAppContext,
) {
    let width = Rc::new(Cell::new(900.0));
    let cx = mount(cx, {
        let width = width.clone();
        move || {
            div()
                .w(px(width.get()))
                .child(
                    FormLayout::new("form")
                        .direction(FormLayoutDirection::HorizontalLabels)
                        .child(TextInput::new("name", "Name"))
                        .child(TextInput::new("address", "Mailing address")),
                )
                .into_any_element()
        }
    });
    let wide = form_frames(cx)[0].0;
    // Room for the longer label on one line, and less than an input's least
    // width beside it.
    width.set(wide + 100.0);
    let frames = form_frames(cx);
    assert!(
        frames[0].0 < wide - 1.0,
        "the label wraps: {frames:?}, {wide} with room"
    );
    assert_eq!(frames[0].0, frames[1].0, "still one column");
}

#[gpui::test]
fn a_horizontal_labels_form_is_no_wider_for_what_wraps_in_it(cx: &mut TestAppContext) {
    let tile = gpui::red();
    let cx = mount(cx, move || {
        div()
            .w(px(500.0))
            .child(
                FormLayout::new("form")
                    .direction(FormLayoutDirection::HorizontalLabels)
                    .child(
                        TextInput::new("name", "Name")
                            .description("As it is on the letters we send you. ".repeat(6))
                            .status(InputStatus::error("This is not a name we know. ".repeat(6))),
                    )
                    .child(
                        RadioList::new("contact", "Contact").item(RadioListItem::new(
                            "email",
                            "Write to the address of my account. ".repeat(6),
                        )),
                    )
                    .child(div().h(px(20.0)).bg(tile)),
            )
            .into_any_element()
    });
    let (frame, row) = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let across = |q: &gpui::Quad| {
            let (x, width) = (q.bounds.origin.x.0 / scale, q.bounds.size.width.0 / scale);
            (x, x + width)
        };
        let quads = &window.rendered_scene().quads;
        let frame = quads.iter().find(|q| q.border_widths.left.0 > 0.0);
        let row = quads.iter().find(|q| q.background == tile.into());
        (across(frame.unwrap()), across(row.unwrap()))
    });
    assert!(frame.0 > 0.0 && frame.1 == 500.0, "the input: {frame:?}");
    assert_eq!(row, (0.0, 500.0), "what is no field takes a whole row");
}

#[gpui::test]
fn a_focused_group_input_keeps_its_border_over_the_next_member(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        InputGroup::new("price", "Price")
            .label_hidden(true)
            .child(InputGroupText::new("$"))
            .child(TextInput::new("amount", "Amount").value("42"))
            .child(InputGroupText::new("USD"))
            .into_any_element()
    });
    cx.update(|window, cx| window.focus_next(cx));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let accent = cx.tokens().color.accent.hsla();
        // GPUI paints a square border as a strip along each side.
        let strips: Vec<_> = window
            .rendered_scene()
            .quads
            .iter()
            .map(|q| {
                let color = q.background.as_solid().unwrap_or_default();
                (q.order, q.bounds.intersect(&q.content_mask.bounds), color)
            })
            .collect();
        let end = strips
            .iter()
            .filter(|(_, _, color)| *color == accent)
            .max_by(|a, b| a.1.left().0.total_cmp(&b.1.left().0))
            .expect("the focused input's end border");
        let over: Vec<_> = strips
            .iter()
            .filter(|(_, strip, _)| strip.contains(&end.1.center()))
            .collect();
        assert!(over.len() > 1, "the next cell starts on that border");
        let top = over.iter().max_by_key(|(order, ..)| *order).unwrap();
        assert_eq!(top.2, accent, "{over:?}");
    });
}

#[gpui::test]
fn tab_goes_through_a_group_in_order(cx: &mut TestAppContext) {
    let typed = Rc::new(RefCell::new(Vec::new()));
    let record = typed.clone();
    let cx = mount(cx, move || {
        let input = |id: &'static str| {
            let record = record.clone();
            TextInput::new(id, id).on_change(move |_, _, _| record.borrow_mut().push(id))
        };
        div()
            .child(
                InputGroup::new("range", "Range")
                    .child(input("from"))
                    .child(input("to")),
            )
            .child(input("after"))
            .into_any_element()
    });
    // Focused, an input paints its border over the row, which must not move
    // it to the end of the Tab order.
    for _ in 0..3 {
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        cx.simulate_input("1");
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    assert_eq!(*typed.borrow(), ["from", "to", "after"]);
}

#[gpui::test]
fn an_input_group_joins_its_members_into_one_row(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        InputGroup::new("price", "Price")
            .label_hidden(true)
            .child(InputGroupText::new("$"))
            .child(TextInput::new("amount", "Amount").value("42"))
            .into_any_element()
    });
    // The bordered boxes: the text cell and the input's frame, with their
    // left edge, width and top-left and top-right corners.
    let boxes = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let mut boxes: Vec<[f32; 4]> = Vec::new();
        for q in &window.rendered_scene().quads {
            if q.border_widths.left.0 == 0.0 {
                continue;
            }
            let found = [
                q.bounds.origin.x.0 / scale,
                q.bounds.size.width.0 / scale,
                q.corner_radii.top_left.0 / scale,
                q.corner_radii.top_right.0 / scale,
            ];
            // GPUI may paint one box in pieces with the same bounds.
            match boxes.iter_mut().find(|b| b[..2] == found[..2]) {
                Some(b) => (b[2], b[3]) = (b[2].max(found[2]), b[3].max(found[3])),
                None => boxes.push(found),
            }
        }
        boxes
    });
    let (border, radius) =
        cx.update(|_, cx| (cx.tokens().size.border_width, cx.tokens().radius.element));
    assert_eq!(boxes.len(), 2, "{boxes:?}");
    let (cell, input) = (boxes[0], boxes[1]);
    assert_eq!(cell[0], 0.0);
    assert_eq!(
        input[0],
        cell[0] + cell[1] - border,
        "the input overlaps the cell's border"
    );
    assert_eq!(
        [cell[2], cell[3]],
        [radius, 0.0],
        "the cell rounds the start only"
    );
    assert_eq!(
        [input[2], input[3]],
        [0.0, radius],
        "the input rounds the end only"
    );
    assert_eq!(input[0] + input[1], 300.0, "the input takes the free width");
}

#[gpui::test]
fn a_scrollable_area_fills_the_room_a_flex_column_leaves(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .flex()
            .flex_col()
            .h(px(120.0))
            .child(div().flex_none().h(px(30.0)))
            .child(
                ScrollableArea::new("area", "Area")
                    .flex_1()
                    .min_h_0()
                    .child(div().h(px(300.0))),
            )
            .into_any_element()
    });
    settle(cx);
    let bounds = cx.update(|window, _| window.find_by_label("Area").bounds());
    assert_eq!(
        (bounds.top(), bounds.size.height),
        (px(30.0), px(90.0)),
        "not as tall as its content"
    );
}

#[gpui::test]
fn a_scrollable_area_takes_focus_and_keys_only_while_it_overflows(cx: &mut TestAppContext) {
    // Rows 30 pixels high, each its own color: `base` plus its index.
    let rows = |n: u32, base: u32| {
        (0..n).map(move |k| div().h(px(30.0)).bg(gpui::rgb(base + k)).into_any_element())
    };
    let cx = mount_in_root(cx, move || {
        div()
            .flex()
            .flex_col()
            .child(
                ScrollableArea::new("fits", "Fits")
                    .height(px(90.0))
                    .children(rows(2, 0x00FF00)),
            )
            .child(
                ScrollableArea::new("overflows", "Overflows")
                    .height(px(90.0))
                    .children(rows(10, 0xFF0000)),
            )
            .into_any_element()
    });
    // How far the overflowing area has scrolled, from a row it shows.
    let scrolled = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            let scene = window.rendered_scene();
            (0..10)
                .find_map(|k| {
                    let color = gpui::Background::from(gpui::Hsla::from(gpui::rgb(0xFF0000 + k)));
                    scene
                        .quads
                        .iter()
                        .find(|q| q.background == color)
                        .map(|q| 90.0 + 30.0 * k as f32 - q.bounds.origin.y.0 / scale)
                })
                .expect("a row shows")
        })
    };
    assert_eq!(scrolled(cx), 0.0);
    activate(cx);
    // The fitting area is no tab stop, so Tab lands on the overflowing one.
    press(cx, "tab");
    press(cx, "down");
    assert_eq!(scrolled(cx), 40.0, "an arrow scrolls a line");
    press(cx, "end");
    assert_eq!(scrolled(cx), 210.0, "End scrolls to the end");
    press(cx, "home");
    assert_eq!(scrolled(cx), 0.0);
}

#[gpui::test]
fn a_metadata_list_lines_its_values_up_and_shows_more_past_its_limit(cx: &mut TestAppContext) {
    // Each value a swatch in its own color: `0x00AA00` plus its index.
    let swatch = |k: u32| div().w(px(10.0)).h(px(10.0)).bg(gpui::rgb(0x00AA00 + k));
    let cx = mount_in_root(cx, move || {
        MetadataList::new("details")
            .max_items(2)
            .item(MetadataListItem::new("A").child(swatch(0)))
            .item(MetadataListItem::new("A longer label").child(swatch(1)))
            .item(MetadataListItem::new("B").child(swatch(2)))
            .into_any_element()
    });
    // The left edge of each value shown, by index.
    let values = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            let scene = window.rendered_scene();
            (0..3)
                .filter_map(|k| {
                    let color = gpui::Background::from(gpui::Hsla::from(gpui::rgb(0x00AA00 + k)));
                    scene
                        .quads
                        .iter()
                        .find(|q| q.background == color)
                        .map(|q| q.bounds.origin.x.0 / scale)
                })
                .collect::<Vec<_>>()
        })
    };
    let shown = values(cx);
    assert_eq!(shown.len(), 2, "the third item waits past the limit");
    assert_eq!(shown[0], shown[1], "values share one column");
    assert!(shown[0] > 16.0, "past the widest label and the gap");
    activate(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(values(cx).len(), 3, "Show more shows every item");
    press(cx, "enter");
    assert_eq!(values(cx).len(), 2, "Show less hides them again");
}
#[gpui::test]
fn a_timer_redraws_when_its_text_changes(cx: &mut TestAppContext) {
    let builds = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let builds = builds.clone();
        move || {
            builds.set(builds.get() + 1);
            // An hour in, the elapsed format changes each minute.
            Timer::new("wait")
                .start_time(std::time::SystemTime::now() - Duration::from_secs(3600))
                .into_any_element()
        }
    });
    cx.run_until_parked();
    let drawn = builds.get();
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert_eq!(builds.get(), drawn, "no redraw within the minute");
    cx.executor().advance_clock(Duration::from_secs(60));
    cx.run_until_parked();
    assert!(builds.get() > drawn, "the next minute redraws");
}
#[gpui::test]
fn a_timer_keeps_its_wake_up_across_frames(cx: &mut TestAppContext) {
    let format = Rc::new(Cell::new(TimerFormat::Elapsed));
    let builds = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let (format, builds) = (format.clone(), builds.clone());
        let start = std::time::SystemTime::now() - Duration::from_secs(3600);
        move || {
            builds.set(builds.get() + 1);
            Timer::new("wait")
                .start_time(start)
                .format(format.get())
                .into_any_element()
        }
    });
    cx.run_until_parked();
    // Only a new task is ready to run: an armed wake-up is not.
    for _ in 0..3 {
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        assert!(!cx.executor().tick(), "a redraw starts no other wake-up");
    }
    // The clock format changes each second, sooner than the minute the
    // elapsed one waits for, and goes on changing.
    format.set(TimerFormat::Clock);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    for _ in 0..2 {
        let drawn = builds.get();
        cx.executor().advance_clock(Duration::from_millis(1100));
        cx.run_until_parked();
        assert!(builds.get() > drawn, "the next second redraws");
    }
}
#[gpui::test]
fn a_live_timestamp_redraws_and_a_still_one_does_not(cx: &mut TestAppContext) {
    for live in [false, true] {
        let builds = Rc::new(Cell::new(0));
        let cx = mount(cx, {
            let builds = builds.clone();
            let value = std::time::SystemTime::now() - Duration::from_secs(30);
            move || {
                builds.set(builds.get() + 1);
                Timestamp::new("seen", value)
                    .format(TimestampFormat::Relative)
                    .live(live)
                    // The pointer rests over it, so a card would open.
                    .has_tooltip(false)
                    .into_any_element()
            }
        });
        cx.run_until_parked();
        let drawn = builds.get();
        // Under a minute, a live phrase refreshes each second.
        cx.executor().advance_clock(Duration::from_millis(1100));
        cx.run_until_parked();
        assert_eq!(builds.get() > drawn, live, "live: {live}");
    }
}

#[gpui::test]
fn a_timestamp_card_copies_a_line_and_shows_it_was_copied(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        // 2025-03-21T20:11:53Z.
        let value = std::time::UNIX_EPOCH + Duration::from_secs(1_742_587_913);
        Timestamp::new("saved", value)
            .format(TimestampFormat::Date)
            .time_zone("UTC")
            .tooltip_entries([
                TimestampTooltipEntry::new().label("UTC"),
                TimestampTooltipEntry::new()
                    .format(TimestampTooltipFormat::SystemDateTime)
                    .label("ISO")
                    .copyable(true),
            ])
            .into_any_element()
    });
    let copy = "Copy 2025-03-21 20:11:53";
    let copies = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| window.find_all_by_label(label).len())
    };
    assert_eq!(copies(cx, copy), 0, "the card is closed");
    activate(cx);
    press(cx, "tab");
    wait(cx, 50);
    assert_eq!(
        copies(cx, copy),
        1,
        "focus opens the card, one copyable line"
    );
    let (x, y) = center_of_label(cx, copy);
    click(cx, x, y);
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("2025-03-21 20:11:53"));
    assert!(copies(cx, "Copied") > 0, "the button says it copied");
    wait(cx, 1600);
    assert_eq!(copies(cx, "Copied"), 0, "and turns back");
}
#[gpui::test]
fn a_clickable_card_runs_on_its_surface_but_not_on_a_nested_button(cx: &mut TestAppContext) {
    let (card, nested) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let disabled = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let (card, nested, disabled) = (card.clone(), nested.clone(), disabled.clone());
        move || {
            let (card, nested) = (card.clone(), nested.clone());
            div()
                .size_full()
                .child(
                    ClickableCard::new("team", "Team")
                        .w(px(240.0))
                        .disabled(disabled.get())
                        .on_click(move |_, _, _| card.set(card.get() + 1))
                        .child(div().h(px(40.0)).child("Team"))
                        .child(
                            div().flex().child(
                                Button::new("invite", "Invite")
                                    .on_click(move |_, _, _| nested.set(nested.get() + 1)),
                            ),
                        ),
                )
                .into_any_element()
        }
    });
    cx.run_until_parked();
    // The card's surface, above the button.
    click(cx, 120.0, 24.0);
    assert_eq!(
        (card.get(), nested.get()),
        (1, 0),
        "a click on the surface runs the card"
    );
    // The button, below the 40px row inside the card's padding.
    click(cx, 30.0, 68.0);
    assert_eq!(
        (card.get(), nested.get()),
        (1, 1),
        "the nested button keeps its click"
    );
    // Tab from the button wraps to the card, the first tab stop.
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(card.get(), 2, "Enter on the focused card runs it");
    disabled.set(true);
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    click(cx, 120.0, 24.0);
    assert_eq!(card.get(), 2, "a disabled card ignores clicks");
}

/// Rows and headers around controls: a press on the control is its own.
#[gpui::test]
fn a_control_in_a_row_keeps_its_click(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::<String>::new()));
    let cx = mount_in_root(cx, {
        let log = log.clone();
        move || {
            let says = |what: &str| {
                let (log, what) = (log.clone(), what.to_owned());
                move || log.borrow_mut().push(what.clone())
            };
            let button = |label: &'static str| {
                let pressed = says(label);
                Button::new(label, label).on_click(move |_, _, _| pressed())
            };
            let (picked, listed) = (says("radio"), says("item"));
            let (toggled, sorted) = (says("row"), says("sort"));
            div()
                .w(px(400.0))
                .child(
                    RadioList::new("plan", "Plan")
                        .item(RadioListItem::new("pro", "Pro").end_content(button("Radio help")))
                        .on_change(move |_, _, _| picked()),
                )
                .child(
                    List::new("files").item(
                        ListItem::new("file", "File")
                            .end_content(button("Item help"))
                            .on_click(move |_, _, _| listed()),
                    ),
                )
                .child(
                    Table::new("people")
                        .columns([TableColumn::with_header(
                            "name",
                            div()
                                .flex()
                                .child(Text::new("Full name"))
                                .child(button("Header help")),
                        )
                        .sortable(true)])
                        .on_sort_change(move |_, _, _| sorted())
                        .expand_row_click(true)
                        .on_toggle_expand(move |_, _, _| toggled())
                        .rows([
                            TableRow::new("ada").detail(Text::new("Detail")).cells([
                                TableCell::new(
                                    div()
                                        .flex()
                                        .child(Text::new("Ada"))
                                        .child(button("Row help")),
                                ),
                            ]),
                            TableRow::new("alan")
                                .expandable(false)
                                .cells([TableCell::text("Alan")]),
                        ]),
                )
                .into_any_element()
        }
    });
    settle(cx);
    for (button, around) in [
        ("Radio help", "radio"),
        ("Item help", "item"),
        ("Header help", "sort"),
        ("Row help", "row"),
    ] {
        let bounds = cx.update(|window, _| window.find_by_label(button).bounds());
        let (x, y) = (f32::from(bounds.left()), f32::from(bounds.center().y));
        click(cx, x + 10.0, y);
        assert_eq!(log.take(), [button]);
        click(cx, x - 5.0, y);
        assert_eq!(log.take(), [around]);
    }
    let bounds = cx.update(|window, _| window.find_by_label("Row help").bounds());
    let below = f32::from(bounds.bottom()) + 24.0;
    click(cx, bounds.left().into(), below);
    assert!(log.take().is_empty(), "a row with nothing to expand");
}

#[gpui::test]
fn a_middle_click_on_a_nested_control_does_not_open_the_card(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        ClickableCard::new("team", "Team")
            .href("https://example.com/team")
            .w(px(240.0))
            .child(div().h(px(40.0)))
            .child(div().flex().child(Button::new("invite", "Invite")))
            .into_any_element()
    });
    cx.run_until_parked();
    let middle_click = |cx: &mut VisualTestContext, x: f32, y: f32| {
        let position = point(px(x), px(y));
        cx.simulate_mouse_down(position, MouseButton::Middle, Modifiers::default());
        cx.simulate_mouse_up(position, MouseButton::Middle, Modifiers::default());
    };
    middle_click(cx, 30.0, 68.0);
    assert_eq!(cx.opened_url(), None);
    middle_click(cx, 120.0, 24.0);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/team"));
}

#[gpui::test]
fn select_all_counts_the_rows_it_can_change(cx: &mut TestAppContext) {
    let selected = Rc::new(Cell::new([true, true, false]));
    let cx = mount(cx, {
        let selected = selected.clone();
        move || {
            let rows = ["Ada", "Alan", "Grace"].into_iter().enumerate();
            Table::new("people")
                .columns([TableColumn::new("name", "Name")])
                .on_select_all(|_, _, _| {})
                .rows(rows.map(|(ix, name)| {
                    TableRow::new(name)
                        .selected(selected.get()[ix])
                        .selection_disabled(ix == 2)
                        .cells([TableCell::text(name)])
                }))
                .into_any_element()
        }
    });
    let all = |cx: &mut VisualTestContext| {
        let boxes = nodes_with_role(cx, "CheckBox");
        let all = boxes.iter().find(|node| node["label"] == "Select all rows");
        all.expect("a select-all checkbox")["toggled"].clone()
    };
    settle(cx);
    assert_eq!(all(cx), "True", "the disabled row does not count");
    let chosen = nodes_with_role(cx, "Row");
    let chosen = chosen.iter().filter(|row| row["selected"] == true).count();
    assert_eq!(chosen, 2, "selected rows say so");
    selected.set([false, false, true]);
    assert_eq!(all(cx), "False");
    selected.set([true, false, false]);
    assert_eq!(all(cx), "Mixed");
}

#[gpui::test]
fn checkbox_list_items_tell_their_states(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        CheckboxList::new("topics", "Topics")
            .value(Vec::<SharedString>::new())
            .status(InputStatus::error("Pick one"))
            .item(CheckboxListItem::new("news", "News").loading(true))
            .into_any_element()
    });
    let node = written_node(cx, "News");
    assert!(node.is_busy());
    assert_eq!(node.invalid(), Some(gpui::accesskit::Invalid::True));
}

#[gpui::test]
fn tab_scrolls_the_control_it_reaches_into_view(cx: &mut TestAppContext) {
    let buttons = || (0..12usize).map(|i| Button::new(("button", i), format!("Button {i}")));
    type Container = Box<dyn Fn() -> AnyElement>;
    let containers: [(&str, Container); 4] = [
        (
            "ScrollableArea",
            Box::new(move || {
                ScrollableArea::new("area", "Area")
                    .height(px(90.0))
                    .children(buttons().map(IntoElement::into_any_element))
                    .into_any_element()
            }),
        ),
        (
            "Drawer",
            Box::new(move || {
                Drawer::new("drawer", "Drawer")
                    .open(true)
                    .children(buttons())
                    .into_any_element()
            }),
        ),
        (
            "Drawer without a scrim",
            Box::new(move || {
                Drawer::new("drawer", "Drawer")
                    .open(true)
                    .has_scrim(false)
                    .children(buttons())
                    .into_any_element()
            }),
        ),
        (
            "Popover",
            Box::new(move || {
                Popover::new("popover", Button::new("go", "Go"))
                    .open(true)
                    .content(div().flex().flex_col().gap(px(20.0)).children(buttons()))
                    .into_any_element()
            }),
        ),
    ];
    for (name, container) in containers {
        let cx = mount_in_root(cx, container);
        cx.simulate_resize(gpui::size(px(300.0), px(200.0)));
        activate(cx);
        for _ in 0..3 {
            wait(cx, 1_000);
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        // The area itself may take focus first.
        for _ in 0..14 {
            press(cx, "tab");
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let last = cx.update(|window, _| {
                let last = window.find_by_label("Button 11");
                (last.focused() == Some(true)).then(|| (last.visible(), last.bounds()))
            });
            if let Some((visible, bounds)) = last {
                let limit = if name == "ScrollableArea" {
                    90.0
                } else {
                    200.0
                };
                assert!(
                    visible && bounds.bottom() <= px(limit),
                    "{name}: {bounds:?}"
                );
                break;
            }
        }
        let focused = cx.update(|window, _| window.find_by_label("Button 11").focused());
        assert_eq!(focused, Some(true), "{name}: Tab reaches the last button");
    }
}

/// The scrollbar thumbs shown, as their bounds in pixels and their color:
/// quads as thick as a resting thumb and at least as long as the shortest.
fn scroll_thumbs(cx: &mut VisualTestContext) -> Vec<([f32; 4], gpui::Hsla)> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let mut thumbs: Vec<_> = window
            .rendered_scene()
            .quads
            .iter()
            .filter_map(|q| {
                let (at, size) = (q.bounds.origin, q.bounds.size);
                let bounds = [at.x.0, at.y.0, size.width.0, size.height.0].map(|v| v / scale);
                let [_, _, w, h] = bounds;
                let thumb = (w - 6.0).abs() < 0.01 && h >= 40.0 - 0.01
                    || (h - 6.0).abs() < 0.01 && w >= 40.0 - 0.01;
                let color = q.background.as_solid()?;
                (thumb && color.a > 0.0).then_some((bounds, color))
            })
            .collect();
        // GPUI draws a rounded quad in several clipped pieces.
        thumbs.dedup();
        thumbs
    })
}

fn always_show_scrollbars(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let base = gpui_asterism::base::Theme::global_mut(cx);
        base.scrollbar = base
            .scrollbar
            .clone()
            .with_mode(gpui_asterism::base::ScrollbarMode::Always);
        window.refresh();
    });
}

#[gpui::test]
fn a_scrollable_area_shows_a_draggable_scrollbar_once_it_scrolls(cx: &mut TestAppContext) {
    let rows = |n: usize| (0..n).map(|_| div().h(px(30.0)).into_any_element());
    let cx = mount_in_root(cx, move || {
        div()
            .child(
                ScrollableArea::new("fits", "Fits")
                    .width(px(200.0))
                    .height(px(90.0))
                    .children(rows(3)),
            )
            .child(
                ScrollableArea::new("overflows", "Overflows")
                    .width(px(200.0))
                    .height(px(90.0))
                    .children(rows(10)),
            )
            .into_any_element()
    });
    cx.update(|_, cx| cx.set_reduce_motion(true));
    if cfg!(target_os = "linux") {
        assert_eq!(scroll_thumbs(cx), [], "at rest it is hidden");
    }
    cx.simulate_event(ScrollEvent {
        position: point(px(20.0), px(135.0)),
        delta: ScrollDelta::Pixels(point(px(0.0), px(-105.0))),
        ..Default::default()
    });
    let neutral = cx.update(|_, cx| cx.tokens().color.neutral.hsla());
    // The shortest thumb is 48px with 4px at each end, so it travels 42px:
    // half of them at half of the 210px of overflow.
    assert_eq!(
        scroll_thumbs(cx),
        [([190.0, 90.0 + 21.0 + 4.0, 6.0, 40.0], neutral)],
        "scrolling shows it, in Astryx's color"
    );
    drag(cx, (193.0, 130.0), (193.0, 300.0));
    assert_eq!(
        scroll_thumbs(cx),
        [([190.0, 90.0 + 42.0 + 4.0, 6.0, 40.0], neutral)],
        "a drag takes it to the end"
    );
}

#[gpui::test]
fn every_scrolling_component_shows_a_scrollbar(cx: &mut TestAppContext) {
    let blocks = || (0..12).map(|_| div().flex_none().h(px(40.0)).w(px(60.0)).into_any_element());
    let names = || (0..30).map(|i| SharedString::from(format!("Item {i}")));
    type Build = Box<dyn Fn() -> AnyElement>;
    let cases: [(&str, usize, Build); 11] = [
        (
            "VStack",
            1,
            Box::new(move || {
                VStack::new()
                    .h(px(120.0))
                    .scrollable("stack")
                    .children(blocks())
                    .into_any_element()
            }),
        ),
        (
            "Layout, with a landmark's role",
            1,
            Box::new(move || {
                div()
                    .size(px(200.0))
                    .child(
                        Layout::new().content(
                            LayoutContent::new()
                                .id("content")
                                .role(Role::Main)
                                .children(blocks()),
                        ),
                    )
                    .into_any_element()
            }),
        ),
        (
            "BottomSheet",
            1,
            Box::new(move || {
                gpui_asterism::BottomSheet::new("sheet", "Sheet")
                    .open(true)
                    .children(blocks())
                    .into_any_element()
            }),
        ),
        (
            "Drawer",
            1,
            Box::new(move || {
                Drawer::new("drawer", "Drawer")
                    .open(true)
                    .children(blocks())
                    .into_any_element()
            }),
        ),
        (
            "SideNav",
            1,
            Box::new(move || {
                div()
                    .h(px(200.0))
                    .child(SideNav::new("nav").children(blocks()))
                    .into_any_element()
            }),
        ),
        (
            "MobileNav",
            1,
            Box::new(move || {
                MobileNav::new("nav")
                    .open(true)
                    .children(blocks())
                    .into_any_element()
            }),
        ),
        (
            "Popover",
            1,
            Box::new(move || {
                Popover::new("popover", Button::new("go", "Go"))
                    .open(true)
                    .content(div().flex().flex_col().children(blocks()))
                    .into_any_element()
            }),
        ),
        (
            "Selector",
            1,
            Box::new(move || {
                Selector::new("fruit", "Fruit")
                    .open(true)
                    .options(names().map(|name| SelectorOption::new(name.clone(), name)))
                    .into_any_element()
            }),
        ),
        (
            "DropdownMenu",
            1,
            Box::new(move || {
                DropdownMenu::new("menu")
                    .open(true)
                    .children(names().map(DropdownMenuItem::new))
                    .into_any_element()
            }),
        ),
        (
            "Table",
            1,
            Box::new(|| {
                div()
                    .w(px(200.0))
                    .child(
                        Table::new("table")
                            .columns([
                                TableColumn::new("a", "A").width(ColumnWidth::Pixel(150.0)),
                                TableColumn::new("b", "B").width(ColumnWidth::Pixel(150.0)),
                            ])
                            .rows([TableRow::new("1")
                                .cells([TableCell::text("One"), TableCell::text("Two")])]),
                    )
                    .into_any_element()
            }),
        ),
        // Astryx hides this one (`scrollbarWidth: 'none'`).
        ("TabList", 0, Box::new(scrolling_tab_list("overview"))),
    ];
    for (name, count, build) in cases {
        let cx = mount_in_root(cx, build);
        cx.simulate_resize(gpui::size(px(300.0), px(300.0)));
        always_show_scrollbars(cx);
        for _ in 0..3 {
            wait(cx, 1_000);
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        assert_eq!(scroll_thumbs(cx).len(), count, "{name}");
    }
}

#[gpui::test]
fn right_to_left_an_area_scrolls_the_way_the_wheel_the_keys_and_the_focus_go(
    cx: &mut TestAppContext,
) {
    const RED: u32 = 0xFF0000;
    let cx = mount_in_root(cx, || {
        ScrollableArea::new("inline", "Inline")
            .axis(gpui_asterism::ScrollAxis::Inline)
            .width(px(200.0))
            .height(px(90.0))
            .child(
                gpui_asterism::HStack::new()
                    .w(px(500.0))
                    .child(Button::new("first", "First").on_click(|_, _, _| {}))
                    .child(div().flex_none().size(px(300.0)).bg(gpui::rgb(RED)))
                    .child(Button::new("last", "Last").on_click(|_, _, _| {})),
            )
            .into_any_element()
    });
    cx.update(|window, cx| {
        gpui_asterism::base::LayoutDirection::Rtl.set_global(cx);
        window.refresh();
    });
    always_show_scrollbars(cx);
    settle(cx);
    let red = |cx: &mut VisualTestContext| {
        settle(cx);
        cx.update(|window, _| {
            let scale = window.scale_factor();
            let color = gpui::Background::from(gpui::Hsla::from(gpui::rgb(RED)));
            let scene = window.rendered_scene();
            let quad = scene.quads.iter().find(|q| q.background == color);
            quad.expect("the red box shows").bounds.origin.x.0 / scale
        })
    };
    let thumb = |cx: &mut VisualTestContext| scroll_thumbs(cx)[0].0;
    let wheel = |cx: &mut VisualTestContext, dx: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(100.0), px(45.0)),
            delta: ScrollDelta::Pixels(point(px(dx), px(0.0))),
            ..Default::default()
        });
    };

    let start = red(cx);
    let [x, _, width, _] = thumb(cx);
    assert!(x + width > 190.0, "the thumb starts at the right: {x}");
    wheel(cx, -50.0);
    assert_eq!(red(cx), start, "nothing lies to the right");
    wheel(cx, 50.0);
    assert_eq!(red(cx), start + 50.0, "the content follows the wheel");
    assert!(thumb(cx)[0] < x, "the thumb moves left");
    wheel(cx, -50.0);
    assert_eq!(red(cx), start);

    press(cx, "tab");
    press(cx, "left");
    assert!(red(cx) > start, "the left arrow shows what lies left");
    press(cx, "right");
    assert_eq!(red(cx), start);

    press(cx, "tab");
    press(cx, "tab");
    let button = focused_button(cx);
    assert_eq!(button.as_deref(), Some("Last"));
    let last = center_of(cx, "Last");
    assert!(last.0 > 0.0, "Tab reveals the last button: {last:?}");
}

#[gpui::test]
fn a_wheel_scrolls_only_the_innermost_area_until_its_end(cx: &mut TestAppContext) {
    let page = gpui::ScrollHandle::new();
    let cx = mount(cx, {
        let page = page.clone();
        move || {
            div()
                .id("page")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&page)
                .child(
                    ScrollableArea::new("inner", "Inner")
                        .height(px(90.0))
                        .children((0..10).map(|k| {
                            div()
                                .h(px(30.0))
                                .bg(gpui::rgb(0xFF0000 + k))
                                .into_any_element()
                        })),
                )
                .child(div().h(px(2000.0)))
                .into_any_element()
        }
    });
    let wheel = |cx: &mut VisualTestContext, dy: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(20.0), px(45.0)),
            delta: ScrollDelta::Pixels(point(px(0.0), px(dy))),
            ..Default::default()
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
    };
    // How far the page and the area inside it have scrolled.
    let scrolled = |cx: &mut VisualTestContext| {
        let page = -f32::from(page.offset().y);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            let scene = window.rendered_scene();
            let inner = (0..10)
                .find_map(|k| {
                    let color = gpui::Background::from(gpui::Hsla::from(gpui::rgb(0xFF0000 + k)));
                    scene
                        .quads
                        .iter()
                        .find(|q| q.background == color)
                        .map(|q| 30.0 * k as f32 - (q.bounds.origin.y.0 / scale + page))
                })
                .expect("a row shows");
            (page, inner)
        })
    };
    assert_eq!(scrolled(cx), (0.0, 0.0));
    wheel(cx, -100.0);
    assert_eq!(
        scrolled(cx),
        (0.0, 100.0),
        "the area scrolls, the page stays"
    );
    wheel(cx, -100.0);
    wheel(cx, -100.0);
    assert_eq!(scrolled(cx).1, 210.0, "the area stops at its end");
    assert_eq!(
        scrolled(cx).0,
        0.0,
        "the wheel that reached it is still the area's"
    );
    wheel(cx, -50.0);
    assert_eq!(scrolled(cx), (50.0, 210.0), "past its end the page scrolls");
}

#[gpui::test]
fn the_wheel_scrolls_the_page_through_a_control_over_content(cx: &mut TestAppContext) {
    let page = gpui::ScrollHandle::new();
    let cx = mount(cx, {
        let page = page.clone();
        move || {
            div()
                .id("page")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&page)
                .child(
                    gpui_asterism::ChatComposer::new("composer")
                        .disabled(true)
                        .on_submit(|_, _, _| {}),
                )
                .child(gpui_asterism::Carousel::new("row").label("Row").children(
                    (0..5).map(|_| div().flex_none().w(px(100.0)).h(px(80.0)).child("x")),
                ))
                .child(div().h(px(2000.0)))
                .into_any_element()
        }
    });
    settle(cx);
    let next = cx.update(|window, _| window.find_by_label("Scroll right").bounds().center());
    for at in [point(px(60.0), px(20.0)), next] {
        page.set_offset(point(px(0.0), px(0.0)));
        settle(cx);
        cx.simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(point(px(0.0), px(-30.0))),
            ..Default::default()
        });
        settle(cx);
        assert_eq!(page.offset().y, px(-30.0), "at {at:?}");
    }
}

#[gpui::test]
fn an_upright_wheel_over_what_scrolls_sideways_scrolls_the_page(cx: &mut TestAppContext) {
    let page = gpui::ScrollHandle::new();
    let cx = mount(cx, {
        let page = page.clone();
        move || {
            div()
                .id("page")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&page)
                .contain_scroll(&page)
                .child(
                    ScrollableArea::new("inner", "Inner")
                        .axis(gpui_asterism::ScrollAxis::Inline)
                        .height(px(90.0))
                        .child(div().w(px(900.0)).h(px(60.0)).bg(gpui::rgb(0xFF0000))),
                )
                .child(div().h(px(2000.0)))
                .into_any_element()
        }
    });
    cx.update(|_, cx| cx.set_reduce_motion(true));
    settle(cx);
    let mut wheel = |dx: f32, dy: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(20.0), px(20.0)),
            delta: ScrollDelta::Lines(point(dx, dy)),
            ..Default::default()
        });
        settle(cx);
        cx.update(|window, _| {
            let color = gpui::Background::from(gpui::Hsla::from(gpui::rgb(0xFF0000)));
            let scale = window.scale_factor();
            let scene = window.rendered_scene();
            let quad = scene.quads.iter().find(|q| q.background == color);
            let origin = quad.expect("the content shows").bounds.origin;
            (origin.x.0 / scale, -f32::from(page.offset().y))
        })
    };
    let (start, _) = wheel(0.0, 0.0);
    let (x, down) = wheel(0.0, -1.0);
    assert_eq!(x, start, "an upright wheel leaves the content");
    assert!(down > 0.0, "and scrolls the page");
    let (x, y) = wheel(-1.0, 0.0);
    assert!(x < start, "a sideways one moves the content");
    assert_eq!(y, down, "and not the page");
}
#[gpui::test]
fn a_selectable_card_toggles_on_its_surface_and_keys(cx: &mut TestAppContext) {
    let selected = Rc::new(Cell::new(false));
    let nested = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let (selected, nested) = (selected.clone(), nested.clone());
        move || {
            let (selected, nested) = (selected.clone(), nested.clone());
            div()
                .size_full()
                .child(
                    SelectableCard::new("plan", "Pro plan")
                        .w(px(240.0))
                        .selected(selected.get())
                        .on_change(move |next, _, _| selected.set(*next))
                        .child(div().h(px(40.0)).child("Pro plan"))
                        .child(
                            div().flex().child(
                                Button::new("details", "Details")
                                    .on_click(move |_, _, _| nested.set(nested.get() + 1)),
                            ),
                        ),
                )
                .into_any_element()
        }
    });
    cx.run_until_parked();
    click(cx, 120.0, 24.0);
    assert!(selected.get(), "a click on the surface selects it");
    click(cx, 120.0, 24.0);
    assert!(!selected.get(), "a second click deselects it");
    click(cx, 30.0, 68.0);
    assert_eq!(
        (selected.get(), nested.get()),
        (false, 1),
        "the nested button keeps its click"
    );
    // Tab from the button wraps to the card's checkbox.
    press(cx, "tab");
    press(cx, "space");
    assert!(selected.get(), "Space toggles the focused card");
}
/// A vertical card group with a hidden label across the 300px harness:
/// cards 40px tall, `spacing 3` (12px) apart, the chosen values in `value`.
fn card_group(
    kind: SelectableCardGroupType,
    value: &Rc<RefCell<Vec<SharedString>>>,
    changes: &Rc<Cell<usize>>,
    disabled: bool,
) -> impl Fn() -> AnyElement + 'static {
    let (value, changes) = (value.clone(), changes.clone());
    move || {
        let (store, changes) = (value.clone(), changes.clone());
        let card = |value: &'static str| {
            SelectableCard::new(value, value)
                .value(value)
                .h(px(40.0))
                .child(value)
        };
        SelectableCardGroup::new("plan", "Plan")
            .kind(kind)
            .label_hidden(true)
            .orientation(gpui_asterism::Axis::Vertical)
            .disabled(disabled)
            .value(value.borrow().clone())
            .on_change(move |next, _, _| {
                *store.borrow_mut() = next.to_vec();
                changes.set(changes.get() + 1);
            })
            .child(card("basic"))
            .child(card("pro"))
            .child(card("team").disabled(true))
            .into_any_element()
    }
}

/// The middle of card `i` of [`card_group`].
fn card_y(i: usize) -> f32 {
    20.0 + 52.0 * i as f32
}

#[gpui::test]
fn a_single_card_group_is_one_radio_group(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(vec![SharedString::from("basic")]));
    let changes = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        card_group(SelectableCardGroupType::Single, &value, &changes, false),
    );
    cx.run_until_parked();
    click(cx, 100.0, card_y(1));
    assert_eq!(*value.borrow(), vec![SharedString::from("pro")]);
    // A chosen card stays chosen, and a disabled one cannot be chosen.
    click(cx, 100.0, card_y(1));
    click(cx, 100.0, card_y(2));
    assert_eq!(changes.get(), 1);

    // One tab stop, entered on the chosen card; the arrow keys move and
    // choose, reaching the disabled card without choosing it, and wrap.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "space");
    press(cx, "enter");
    assert_eq!(changes.get(), 1, "the chosen card's keys report nothing");
    press(cx, "down");
    assert_eq!(changes.get(), 1, "focus reaches the disabled card");
    press(cx, "down");
    assert_eq!(*value.borrow(), vec![SharedString::from("basic")]);
    press(cx, "down");
    assert_eq!(*value.borrow(), vec![SharedString::from("pro")]);
    cx.update(|window, cx| window.focus_next(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "space");
    assert_eq!(changes.get(), 3, "Tab leaves the group at once");
}

#[gpui::test]
fn a_clearable_card_group_clears_by_click_and_space(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(vec![SharedString::from("basic")]));
    let changes = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        card_group(
            SelectableCardGroupType::SingleClearable,
            &value,
            &changes,
            false,
        ),
    );
    cx.run_until_parked();
    click(cx, 100.0, card_y(1));
    assert_eq!(*value.borrow(), vec![SharedString::from("pro")]);
    click(cx, 100.0, card_y(1));
    assert!(value.borrow().is_empty(), "the chosen card clears");
    click(cx, 100.0, card_y(2));
    assert_eq!(changes.get(), 2, "the disabled card reports nothing");

    // The first card is the tab stop of a cleared group.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "enter");
    assert_eq!(*value.borrow(), vec![SharedString::from("basic")]);
    press(cx, "enter");
    assert_eq!(changes.get(), 3, "Enter never clears");
    press(cx, "space");
    assert!(value.borrow().is_empty(), "Space clears, and only clears");
    assert_eq!(changes.get(), 4);
    press(cx, "space");
    assert_eq!(*value.borrow(), vec![SharedString::from("basic")]);
    press(cx, "down");
    assert_eq!(*value.borrow(), vec![SharedString::from("pro")]);
}

#[gpui::test]
fn a_multiple_card_group_is_a_group_of_checkboxes(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(Vec::new()));
    let changes = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        card_group(SelectableCardGroupType::Multiple, &value, &changes, false),
    );
    cx.run_until_parked();
    click(cx, 100.0, card_y(1));
    click(cx, 100.0, card_y(0));
    assert_eq!(
        *value.borrow(),
        vec![SharedString::from("pro"), SharedString::from("basic")],
        "the newest choice comes last"
    );
    click(cx, 100.0, card_y(1));
    assert_eq!(*value.borrow(), vec![SharedString::from("basic")]);
    click(cx, 100.0, card_y(2));
    assert_eq!(changes.get(), 3, "the disabled card reports nothing");

    // Each card is its own tab stop.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
        window.focus_next(cx);
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "space");
    assert_eq!(
        *value.borrow(),
        vec![SharedString::from("basic"), SharedString::from("pro")]
    );
}

#[gpui::test]
fn a_disabled_card_group_keeps_its_tab_stop(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(vec![SharedString::from("basic")]));
    let changes = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        card_group(SelectableCardGroupType::Single, &value, &changes, true),
    );
    cx.run_until_parked();
    click(cx, 100.0, card_y(1));
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    cx.update(|window, cx| assert!(window.focused(cx).is_some(), "a card takes focus"));
    press(cx, "down");
    press(cx, "space");
    assert_eq!(changes.get(), 0, "nothing in a disabled group chooses");
}

#[gpui::test]
fn a_token_keeps_its_remove_click_apart_from_its_own(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let removes = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let (clicks, removes) = (clicks.clone(), removes.clone());
        move || {
            let (clicks, removes) = (clicks.clone(), removes.clone());
            div()
                .size_full()
                .flex()
                .items_start()
                .child(
                    Token::new("tag", "Design")
                        .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                        .on_remove(move |_, _, _| removes.set(removes.get() + 1)),
                )
                .into_any_element()
        }
    });
    cx.run_until_parked();
    let end = token_end(cx);
    // The label, then the padding before it.
    click(cx, 30.0, 12.0);
    click(cx, 3.0, 12.0);
    assert_eq!(
        (clicks.get(), removes.get()),
        (2, 0),
        "the token's surface runs its action"
    );
    // The remove button ends a spacing step short of the token's end.
    click(cx, end - 12.0, 12.0);
    assert_eq!(
        (clicks.get(), removes.get()),
        (2, 1),
        "the remove button keeps its click"
    );
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(
        clicks.get(),
        3,
        "Enter on the focused token runs its action"
    );
    press(cx, "tab");
    press(cx, "space");
    assert_eq!(
        (clicks.get(), removes.get()),
        (3, 2),
        "the remove button is the next tab stop"
    );
}

/// A thumbnail at the window's origin, counting opens and removes.
fn thumbnail(
    cx: &mut TestAppContext,
    disabled: bool,
) -> (&mut VisualTestContext, Rc<Cell<usize>>, Rc<Cell<usize>>) {
    let opens = Rc::new(Cell::new(0));
    let removes = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let (opens, removes) = (opens.clone(), removes.clone());
        move || {
            let (opens, removes) = (opens.clone(), removes.clone());
            div()
                .size_full()
                .flex()
                .items_start()
                .child(
                    Thumbnail::new("photo")
                        .label("beach.png")
                        .show_remove_on(ThumbnailShowRemoveOn::Always)
                        .disabled(disabled)
                        .on_click(move |_, _, _| opens.set(opens.get() + 1))
                        .on_remove(move |_, _, _| removes.set(removes.get() + 1)),
                )
                .into_any_element()
        }
    });
    (cx, opens, removes)
}

#[gpui::test]
fn a_thumbnail_keeps_its_remove_click_apart_from_opening(cx: &mut TestAppContext) {
    let (cx, opens, removes) = thumbnail(cx, false);
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(opens.get(), 1, "Enter on the focused image opens it");
    press(cx, "tab");
    press(cx, "space");
    assert_eq!(
        (opens.get(), removes.get()),
        (1, 1),
        "the remove button is the next tab stop"
    );
    click(cx, 32.0, 44.0);
    assert_eq!((opens.get(), removes.get()), (2, 1), "the image opens");
    // The 20px remove button sits a spacing step in from the top end corner.
    click(cx, 50.0, 14.0);
    assert_eq!(
        (opens.get(), removes.get()),
        (2, 2),
        "the remove button keeps its click"
    );
    press(cx, "shift-tab");
    press(cx, "enter");
    assert_eq!(opens.get(), 3, "the keyboard opens it after that press");
}

#[gpui::test]
fn a_thumbnail_keeps_its_presses_from_a_clickable_parent(cx: &mut TestAppContext) {
    let (outer, removes) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let cx = mount_in_root(cx, {
        let (outer, removes) = (outer.clone(), removes.clone());
        move || {
            let (outer, removes) = (outer.clone(), removes.clone());
            div()
                .id("row")
                .size_full()
                .flex()
                .items_start()
                .on_click(move |_, _, _| outer.set(outer.get() + 1))
                .child(
                    Thumbnail::new("photo")
                        .show_remove_on(ThumbnailShowRemoveOn::Always)
                        .loading(true)
                        .on_click(|_, _, _| panic!("it is loading"))
                        .on_remove(move |_, _, _| removes.set(removes.get() + 1)),
                )
                .into_any_element()
        }
    });
    click(cx, 32.0, 44.0);
    click(cx, 50.0, 14.0);
    assert_eq!((outer.get(), removes.get()), (0, 1));
    click(cx, 250.0, 250.0);
    assert_eq!(outer.get(), 1);
}

#[gpui::test]
fn a_disabled_thumbnail_keeps_its_tab_stops_but_does_nothing(cx: &mut TestAppContext) {
    let (cx, opens, removes) = thumbnail(cx, true);
    click(cx, 32.0, 44.0);
    click(cx, 50.0, 14.0);
    let focused = |cx: &mut VisualTestContext| cx.update(|window, cx| window.focused(cx));
    press(cx, "tab");
    let open = focused(cx).expect("the image keeps its tab stop");
    press(cx, "enter");
    press(cx, "tab");
    let remove = focused(cx).expect("the remove button keeps its tab stop");
    assert_ne!(open, remove);
    press(cx, "space");
    assert_eq!((opens.get(), removes.get()), (0, 0), "nothing runs");
}

#[gpui::test]
fn a_thumbnail_shows_its_remove_button_on_hover_and_focus(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        Thumbnail::new("photo")
            .on_remove(|_, _, _| {})
            .into_any_element()
    });
    // The remove button's scrim, drawn at full strength once shown.
    assert_eq!(scrims(cx), 0, "hidden at first");
    hover(cx, 32.0, 44.0);
    wait(cx, 300);
    assert!(scrims(cx) > 0, "the pointer is over it");
    hover(cx, 290.0, 290.0);
    wait(cx, 300);
    assert_eq!(scrims(cx), 0, "the pointer left");
    activate(cx);
    press(cx, "tab");
    wait(cx, 300);
    assert!(scrims(cx) > 0, "focus is on the remove button");
}
/// The right edge of the token's fill: the quad a medium token's height
/// tall (24px) at the window's origin, where the test mounts it.
fn token_end(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .find(|q| q.bounds.origin.x.0 == 0.0 && q.bounds.size.height.0 / scale == 24.0)
            .map(|q| q.bounds.size.width.0 / scale)
            .expect("the token's fill")
    })
}

#[gpui::test]
fn a_checkbox_list_row_toggles_its_value(cx: &mut TestAppContext) {
    let values: Rc<RefCell<Vec<SharedString>>> = Rc::new(RefCell::new(vec!["email".into()]));
    let cx = mount_in_root(cx, {
        let values = values.clone();
        move || {
            let next = values.clone();
            div()
                .size_full()
                .child(
                    CheckboxList::new("notify", "Notify me by")
                        .label_hidden(true)
                        .width(px(280.0))
                        .value(values.borrow().clone())
                        .item(CheckboxListItem::new("email", "Email"))
                        .item(CheckboxListItem::new("sms", "SMS"))
                        .item(CheckboxListItem::new("post", "Post").disabled(true))
                        .on_change(move |v, _, _| *next.borrow_mut() = v.clone()),
                )
                .into_any_element()
        }
    });
    cx.run_until_parked();
    // Balanced rows are 40px tall (8px padding around a 24px box).
    let row = |n: f32| 20.0 + 40.0 * n;
    click(cx, 200.0, row(1.0));
    assert_eq!(
        *values.borrow(),
        ["email", "sms"],
        "a press on the row checks it"
    );
    click(cx, 20.0, row(0.0));
    assert_eq!(
        *values.borrow(),
        ["sms"],
        "a press on the checkbox toggles it once"
    );
    click(cx, 200.0, row(2.0));
    assert_eq!(
        *values.borrow(),
        ["sms"],
        "a disabled row ignores the press"
    );
    // The click focused Email's checkbox; Tab moves on to SMS's.
    press(cx, "tab");
    press(cx, "space");
    assert!(
        values.borrow().is_empty(),
        "Space toggles the focused checkbox"
    );
}

/// The toasts a viewport shows: one close button each.
fn shown_toasts(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, _| window.find_all_by_label("Dismiss notification").len())
}

/// The center of the one element named `label`.
fn center_of_label(cx: &mut VisualTestContext, label: &str) -> (f32, f32) {
    let center = cx.update(|window, _| window.find_by_label(label).bounds().center());
    (f32::from(center.x), f32::from(center.y))
}

/// Frames past a toast's exit, which removes it once drawn out.
fn settle_toasts(cx: &mut VisualTestContext) {
    for _ in 0..6 {
        wait(cx, 200);
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

#[gpui::test]
fn a_shown_toast_hides_itself_unless_held_and_its_close_button_dismisses_it(
    cx: &mut TestAppContext,
) {
    let cx = mount(cx, || div().child(ToastViewport::new()).into_any_element());
    activate(cx);
    let hidden = Rc::new(RefCell::new(Vec::new()));
    let on_hide = |hidden: &Rc<RefCell<Vec<ToastDismissReason>>>| {
        let hidden = hidden.clone();
        move |reason: &ToastDismissReason, _: &mut Window, _: &mut gpui_asterism::App| {
            hidden.borrow_mut().push(*reason);
        }
    };

    // An info toast hides itself after its five seconds.
    let options = ToastOptions::new("Draft saved").on_hide(on_hide(&hidden));
    cx.update(|_, cx| show_toast(options, cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(shown_toasts(cx), 1);
    wait(cx, 4_000);
    assert!(hidden.borrow().is_empty(), "still showing at four seconds");
    wait(cx, 1_500);
    assert_eq!(*hidden.borrow(), [ToastDismissReason::Auto]);
    settle_toasts(cx);
    assert_eq!(shown_toasts(cx), 0, "gone once it has faded out");

    // The pointer over it holds the timer; leaving resumes it.
    let options = ToastOptions::new("Message sent").on_hide(on_hide(&hidden));
    cx.update(|_, cx| show_toast(options, cx));
    settle_toasts(cx);
    let close = cx.update(|window, _| window.find_by_label("Dismiss notification").bounds());
    let card = (
        f32::from(close.origin.x) - 100.0,
        f32::from(close.center().y),
    );
    hover(cx, card.0, card.1);
    wait(cx, 10_000);
    assert_eq!(hidden.borrow().len(), 1, "held under the pointer");
    hover(cx, 1.0, 1.0);
    wait(cx, 6_000);
    assert_eq!(hidden.borrow().len(), 2, "resumed once the pointer left");
    settle_toasts(cx);

    // An error toast stays until its close button dismisses it.
    let options = ToastOptions::new("Couldn't send the message")
        .kind(ToastType::Error)
        .on_hide(on_hide(&hidden));
    cx.update(|_, cx| show_toast(options, cx));
    settle_toasts(cx);
    wait(cx, 30_000);
    assert_eq!(shown_toasts(cx), 1, "an error toast stays");
    let close = center_of_label(cx, "Dismiss notification");
    click(cx, close.0, close.1);
    assert_eq!(hidden.borrow().last(), Some(&ToastDismissReason::Manual));
    settle_toasts(cx);
    assert_eq!(shown_toasts(cx), 0);
}

/// A view that hears its toasts leave with `cx.listener`.
struct Notifying {
    left: Vec<(ToastDismissReason, gpui::WindowId)>,
}

impl Render for Notifying {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div().child(ToastViewport::new())
    }
}

#[gpui::test]
fn a_view_hears_its_toast_leave_in_the_window_that_shows_it(cx: &mut TestAppContext) {
    cx.update(gpui_asterism::init);
    // Another window, without toasts, opened before and one after.
    cx.add_window(|_, _| Listening { heard: Vec::new() });
    let (view, cx) = cx.add_window_view(|_, _| Notifying { left: Vec::new() });
    cx.cx.add_window(|_, _| Listening { heard: Vec::new() });
    let show = |cx: &mut VisualTestContext| {
        let toast = view.update_in(cx, |_, _, cx| {
            let options = ToastOptions::new("Saved").on_hide(cx.listener(
                |this: &mut Notifying, reason: &ToastDismissReason, window, _| {
                    this.left
                        .push((*reason, window.window_handle().window_id()));
                },
            ));
            show_toast(options, cx)
        });
        settle_toasts(cx);
        toast
    };
    let here = cx.update(|window, _| window.window_handle().window_id());

    // From outside a window, from inside the one it is in, and by itself.
    let toast = show(cx);
    cx.cx.update(|cx| toast.dismiss(cx));
    settle_toasts(cx);
    let toast = show(cx);
    view.update_in(cx, |_, _, cx| toast.dismiss(cx));
    settle_toasts(cx);
    activate(cx);
    show(cx);
    wait(cx, 6_000);
    let left = view.read_with(cx, |view, _| view.left.clone());
    assert_eq!(
        left,
        [
            (ToastDismissReason::Manual, here),
            (ToastDismissReason::Manual, here),
            (ToastDismissReason::Auto, here),
        ]
    );
}

#[gpui::test]
fn toasts_with_one_id_share_a_place_and_f6_reaches_the_newest(cx: &mut TestAppContext) {
    let cx = mount(cx, || div().child(ToastViewport::new()).into_any_element());
    cx.update(|_, cx| {
        show_toast(ToastOptions::new("Syncing 1 file").unique_id("sync"), cx);
        show_toast(ToastOptions::new("Syncing 2 files").unique_id("sync"), cx);
        show_toast(
            ToastOptions::new("Syncing 3 files")
                .unique_id("sync")
                .collision_behavior(ToastCollisionBehavior::Ignore),
            cx,
        );
    });
    settle_toasts(cx);
    assert_eq!(
        shown_toasts(cx),
        1,
        "an overwrite replaces, an ignore drops"
    );

    let handle = cx.update(|_, cx| show_toast(ToastOptions::new("Copied"), cx));
    settle_toasts(cx);
    assert_eq!(shown_toasts(cx), 2);

    cx.update(|_, cx| handle.dismiss(cx));
    settle_toasts(cx);
    assert_eq!(shown_toasts(cx), 1, "a handle dismisses its toast");

    // F6 moves focus to the newest toast's first control, its close button
    // here, which Space presses.
    cx.update(|_, cx| show_toast(ToastOptions::new("Copied"), cx));
    settle_toasts(cx);
    assert!(cx.update(|window, cx| window.focused(cx).is_none()));
    press(cx, "f6");
    assert!(cx.update(|window, cx| window.focused(cx).is_some()));
    press(cx, "space");
    settle_toasts(cx);
    assert_eq!(shown_toasts(cx), 1, "Space on the focused close button");
}

#[gpui::test]
fn chat_messages_say_who_sent_them_and_how_far_they_got(cx: &mut TestAppContext) {
    use gpui_asterism::{
        ChatMessage, ChatMessageBubble, ChatMessageList, ChatMessageMetadata, ChatMessageSender,
        ChatMessageStatus,
    };
    let cx = mount(cx, || {
        ChatMessageList::new("log")
            .child(
                ChatMessage::new("question", ChatMessageSender::User).child(
                    ChatMessageBubble::new()
                        .metadata(
                            ChatMessageMetadata::new("question-meta")
                                .status(ChatMessageStatus::Delivered),
                        )
                        .child("Hello?"),
                ),
            )
            .child(
                ChatMessage::new("answer", ChatMessageSender::Assistant)
                    .name("Navi")
                    .child("Hello!"),
            )
            .child(
                ChatMessage::new("notice", ChatMessageSender::System)
                    .name("Not shown")
                    .child("Navi left"),
            )
            .into_any_element()
    });
    let tree = accessibility_tree(cx).to_string();
    assert!(tree.contains("Log"), "{tree}");
    let names: BTreeSet<String> = accessibility_nodes(cx)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    for expected in [
        "Message from user",
        "Message delivered",
        "Navi",
        "Message from system",
    ] {
        assert!(names.contains(expected), "{expected}: {names:?}");
    }
    assert!(!names.contains("Not shown"), "{names:?}");
}

#[gpui::test]
fn a_message_list_loads_older_messages_each_time_its_top_comes_into_view(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatMessage, ChatMessageBubble, ChatMessageList, ChatMessageSender};
    let loads = Rc::new(Cell::new(0));
    let scroll = ScrollHandle::new();
    let cx = mount(cx, {
        let (loads, scroll) = (loads.clone(), scroll.clone());
        move || {
            let loads = loads.clone();
            div()
                .id("view")
                .h(px(100.0))
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .child(
                    ChatMessageList::new("log")
                        .on_scroll_to_top(move |(), _, cx| {
                            loads.set(loads.get() + 1);
                            cx.background_executor().timer(Duration::from_millis(100))
                        })
                        .children((0..8usize).map(|i| {
                            ChatMessage::new(i, ChatMessageSender::Assistant)
                                .child(ChatMessageBubble::new().child("Hello"))
                        })),
                )
                .into_any_element()
        }
    });
    let draw = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    };
    draw(cx);
    assert_eq!(loads.get(), 1, "the top is in view to begin with");
    assert!(
        cx.update(|window, _| turning_arcs(window)) > 0,
        "a spinner shows meanwhile"
    );
    wait(cx, 150);
    draw(cx);
    assert_eq!(cx.update(|window, _| turning_arcs(window)), 0);
    assert_eq!(loads.get(), 1, "it does not load again while it stays");

    scroll.set_offset(point(px(0.0), px(-200.0)));
    cx.update(|window, _| window.refresh());
    draw(cx);
    assert_eq!(loads.get(), 1);
    scroll.set_offset(point(px(0.0), px(0.0)));
    cx.update(|window, _| window.refresh());
    draw(cx);
    draw(cx);
    assert_eq!(loads.get(), 2, "coming back loads again");
}

#[gpui::test]
fn tool_calls_open_from_the_keyboard_and_keep_closed_rows_out_of_reach(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatToolCall, ChatToolCallStatus, ChatToolCalls};
    const READ: &str = "Complete read_file Button.tsx 120ms";
    const LATEST: &str = "Error: Exit code 1 run_tests cargo test 2";
    let after = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let after = after.clone();
        move || {
            let after = after.clone();
            div()
                .flex()
                .flex_col()
                .items_start()
                .child(ChatToolCalls::new(
                    "calls",
                    [
                        ChatToolCall::new("read_file")
                            .target("Button.tsx")
                            .duration("120ms")
                            .result_detail(Button::new("copy", "Copy output")),
                        ChatToolCall::new("run_tests")
                            .target("cargo test")
                            .status(ChatToolCallStatus::Error)
                            .duration("9s")
                            .error_message("Exit code 1"),
                    ],
                ))
                .child(
                    Button::new("after", "After")
                        .on_click(move |_, _, _| after.set(after.get() + 1)),
                )
                .into_any_element()
        }
    });
    let settle = |cx: &mut VisualTestContext| {
        for _ in 0..3 {
            wait(cx, 1_000);
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    };
    let names = |cx: &mut VisualTestContext| -> BTreeSet<String> {
        accessibility_nodes(cx)
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    };
    let closed = names(cx);
    assert!(closed.contains(LATEST), "{closed:?}");
    assert!(!closed.contains(READ), "{closed:?}");
    let closed_at = center_of_label(cx, "After").1;

    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(after.get(), 1, "Tab passes over the closed rows");

    press(cx, "shift-tab");
    press(cx, "enter");
    wait(cx, 60);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let opening_at = center_of_label(cx, "After").1;
    settle(cx);
    let open_at = center_of_label(cx, "After").1;
    assert!(
        closed_at < opening_at && opening_at < open_at,
        "the list unfolds: {closed_at}, {opening_at}, {open_at}"
    );
    let open = names(cx);
    for expected in [
        "2 tool calls",
        READ,
        "Error: Exit code 1 run_tests cargo test",
    ] {
        assert!(open.contains(expected), "{expected}: {open:?}");
    }
    assert!(!open.contains("Copy output"), "{open:?}");

    press(cx, "tab");
    press(cx, "space");
    settle(cx);
    assert!(
        names(cx).contains("Copy output"),
        "Space shows a row's detail"
    );
    press(cx, "enter");
    settle(cx);
    assert!(!names(cx).contains("Copy output"), "Enter hides it again");

    press(cx, "shift-tab");
    press(cx, "space");
    settle(cx);
    assert!(!names(cx).contains(READ), "the list closes again");
    let closed_again = center_of_label(cx, "After").1;
    assert!((closed_again - closed_at).abs() < 0.01);
}

#[gpui::test]
fn controlled_tool_calls_report_and_a_failed_one_explains_itself(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatToolCall, ChatToolCallStatus, ChatToolCalls};
    let asked = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let asked = asked.clone();
        move || {
            let asked = asked.clone();
            div()
                .pt(px(100.0))
                .pl(px(100.0))
                .child(
                    ChatToolCalls::new(
                        "group",
                        [ChatToolCall::new("read"), ChatToolCall::new("edit")],
                    )
                    .open(true)
                    .label("Two steps")
                    .on_open_change(move |open, _, _| asked.borrow_mut().push(*open)),
                )
                .child(ChatToolCalls::new(
                    "single",
                    [ChatToolCall::new("run")
                        .status(ChatToolCallStatus::Error)
                        .error_message("Exit code 1")],
                ))
                .child(ChatToolCalls::new("none", []))
                .into_any_element()
        }
    });
    let heading = center_of_label(cx, "Two steps");
    click(cx, heading.0, heading.1);
    wait(cx, 1_000);
    assert_eq!(*asked.borrow(), [false]);
    assert!(
        accessibility_nodes(cx)
            .iter()
            .any(|(n, _)| n == "Two steps"),
        "it stays open until told otherwise"
    );

    assert!(
        accessibility_nodes(cx)
            .iter()
            .any(|(n, _)| n.starts_with("Error: Exit code 1 "))
    );
    // The 16px icon starts the failed call's 24px row, spacing-2 under the
    // heading's and two others.
    let icon = (108.0, heading.1 + 3.0 * 24.0 + 8.0);
    assert!(tooltip_surface(cx).is_none());
    hover(cx, icon.0, icon.1);
    wait(cx, 250);
    assert!(
        tooltip_surface(cx).is_some(),
        "its message shows in a tooltip"
    );
}

#[gpui::test]
fn a_composer_drawer_folds_and_keeps_its_items_out_of_reach(cx: &mut TestAppContext) {
    use gpui_asterism::ChatComposerDrawer;
    let (item, after) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (item, after, changes) = (item.clone(), after.clone(), changes.clone());
        move || {
            let (item, after, changes) = (item.clone(), after.clone(), changes.clone());
            div()
                .flex()
                .flex_col()
                .child(
                    ChatComposerDrawer::new("drawer")
                        .count(1)
                        .label("Files")
                        .on_collapsed_change(move |collapsed, _, _| {
                            changes.borrow_mut().push(*collapsed);
                        })
                        .child(
                            Button::new("item", "Item")
                                .on_click(move |_, _, _| item.set(item.get() + 1)),
                        ),
                )
                .child(
                    Button::new("after", "After")
                        .on_click(move |_, _, _| after.set(after.get() + 1)),
                )
                .into_any_element()
        }
    });
    let settle = |cx: &mut VisualTestContext| {
        for _ in 0..3 {
            wait(cx, 1_000);
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    };
    let shows = |cx: &mut VisualTestContext, label: &str| {
        accessibility_nodes(cx)
            .iter()
            .any(|(name, _)| name == label)
    };
    assert!(shows(cx, "Collapse Files") && shows(cx, "Item"));
    let open_at = center_of_label(cx, "After").1;

    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(item.get(), 1, "Tab reaches the items");

    press(cx, "shift-tab");
    press(cx, "space");
    settle(cx);
    assert_eq!(*changes.borrow(), [true]);
    assert!(shows(cx, "Expand Files") && !shows(cx, "Item"));
    let folded_at = center_of_label(cx, "After").1;
    assert!(folded_at < open_at, "{folded_at} < {open_at}");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!((item.get(), after.get()), (1, 1), "Tab passes over them");

    let handle = center_of_label(cx, "Expand Files");
    click(cx, handle.0, handle.1);
    settle(cx);
    assert_eq!(*changes.borrow(), [true, false]);
    assert!(shows(cx, "Item"));
    assert!((center_of_label(cx, "After").1 - open_at).abs() < 0.01);
}

#[gpui::test]
fn a_controlled_composer_drawer_waits_and_one_without_a_count_stays_open(cx: &mut TestAppContext) {
    use gpui_asterism::ChatComposerDrawer;
    let asked = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let asked = asked.clone();
        move || {
            let asked = asked.clone();
            div()
                .child(
                    ChatComposerDrawer::new("controlled")
                        .count(1)
                        .collapsed(true)
                        .on_collapsed_change(move |next, _, _| asked.borrow_mut().push(*next))
                        .child(Button::new("held", "Held")),
                )
                .child(
                    ChatComposerDrawer::new("plain")
                        .collapsed(true)
                        .child(Button::new("shown", "Shown")),
                )
                .into_any_element()
        }
    });
    let names = |cx: &mut VisualTestContext| -> BTreeSet<String> {
        accessibility_nodes(cx)
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    };
    let handle = center_of_label(cx, "Expand Items");
    click(cx, handle.0, handle.1);
    wait(cx, 1_000);
    assert_eq!(*asked.borrow(), [false]);
    let names = names(cx);
    assert!(
        names.contains("Expand Items") && !names.contains("Held"),
        "{names:?}"
    );
    assert!(names.contains("Shown"), "{names:?}");
}

/// What a mounted composer input reports, and the value it is given: none
/// leaves it to itself.
#[derive(Clone, Default)]
struct ComposerLog {
    value: Rc<RefCell<Option<SharedString>>>,
    changes: Rc<RefCell<Vec<String>>>,
    sent: Rc<RefCell<Vec<String>>>,
    handle: gpui_asterism::ChatComposerInputHandle,
}

impl ComposerLog {
    fn last(&self) -> String {
        self.changes.borrow().last().cloned().unwrap_or_default()
    }
}

/// A composer input under room for its menu, focused.
fn mount_composer<'a>(
    cx: &'a mut TestAppContext,
    log: &ComposerLog,
    configure: impl Fn(gpui_asterism::ChatComposerInput) -> gpui_asterism::ChatComposerInput + 'static,
) -> &'a mut VisualTestContext {
    let shared = log.clone();
    let cx = mount_in_root(cx, move || {
        let (changes, sent) = (shared.changes.clone(), shared.sent.clone());
        let input = gpui_asterism::ChatComposerInput::new("message")
            .handle(&shared.handle)
            .on_change(move |value, _, _| changes.borrow_mut().push(value.to_string()))
            .on_submit(move |value, _, _| sent.borrow_mut().push(value.to_string()))
            .when_some(shared.value.borrow().clone(), |input, value| {
                input.value(value)
            });
        div()
            .pt(px(200.0))
            .child(configure(input))
            .into_any_element()
    });
    activate(cx);
    let handle = log.handle.clone();
    cx.update(|window, cx| handle.focus(window, cx));
    settle(cx);
    cx
}

/// A whole composer, 300px wide at the window's origin. `log.value` controls
/// it, unless it is `None`.
fn mount_whole_composer<'a>(
    cx: &'a mut TestAppContext,
    log: &ComposerLog,
    configure: impl Fn(gpui_asterism::ChatComposer) -> gpui_asterism::ChatComposer + 'static,
) -> &'a mut VisualTestContext {
    let shared = log.clone();
    let cx = mount_in_root(cx, move || {
        let (changes, sent) = (shared.changes.clone(), shared.sent.clone());
        let composer = gpui_asterism::ChatComposer::new("composer")
            .input(gpui_asterism::ChatComposerInput::new("message").handle(&shared.handle))
            .on_change(move |value, _, _| changes.borrow_mut().push(value.to_string()))
            .on_submit(move |value, _, _| sent.borrow_mut().push(value.to_string()))
            .when_some(shared.value.borrow().clone(), |composer, value| {
                composer.value(value)
            });
        div()
            .w(px(300.0))
            .child(configure(composer))
            .into_any_element()
    });
    activate(cx);
    settle(cx);
    cx
}

#[gpui::test]
fn a_composer_keeps_its_message_and_sends_it(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_whole_composer(cx, &log, |composer| composer);
    let value = |cx: &mut VisualTestContext| cx.update(|_, cx| log.handle.value(cx));
    // The room between the text and the footer's button.
    cx.simulate_click(point(px(100.0), px(60.0)), Modifiers::none());
    settle(cx);
    write(cx, " one ");
    assert_eq!(value(cx), " one ", "a press beside the input focuses it");
    press_settled(cx, "enter");
    assert_eq!(*log.sent.borrow(), ["one"]);
    assert_eq!(value(cx), "");

    write(cx, "two");
    let (x, y) = center_of_label(cx, "Send");
    let send = point(px(x), px(y));
    cx.simulate_click(send, Modifiers::none());
    settle(cx);
    assert_eq!(*log.sent.borrow(), ["one", "two"]);
    assert_eq!(value(cx), "", "the button empties it too");
    assert_eq!(log.last(), "");
    cx.simulate_click(send, Modifiers::none());
    settle(cx);
    assert_eq!(log.sent.borrow().len(), 2, "nothing to send");
}

#[gpui::test]
fn a_press_beside_the_text_puts_the_caret_after_it(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_whole_composer(cx, &log, |composer| composer);
    let beside = point(px(100.0), px(60.0));
    cx.simulate_click(beside, Modifiers::none());
    settle(cx);
    write(cx, "one");
    press_settled(cx, "left");
    press_settled(cx, "left");
    cx.simulate_click(beside, Modifiers::none());
    settle(cx);
    write(cx, " two");
    assert_eq!(cx.update(|_, cx| log.handle.value(cx)), "one two");
}

#[gpui::test]
fn an_input_with_its_own_value_still_sends_through_its_composer(cx: &mut TestAppContext) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let handle = gpui_asterism::ChatComposerInputHandle::default();
    let cx = mount_in_root(cx, {
        let (sent, changes, handle) = (sent.clone(), changes.clone(), handle.clone());
        move || {
            let (sent, changes) = (sent.clone(), changes.clone());
            let value = changes.borrow().last().cloned().unwrap_or_default();
            gpui_asterism::ChatComposer::new("composer")
                .input(
                    gpui_asterism::ChatComposerInput::new("message")
                        .handle(&handle)
                        .value(value)
                        .on_change(move |value, _, _| changes.borrow_mut().push(value.clone())),
                )
                .on_change(|value, _, _| assert!(value.is_empty()))
                .on_submit(move |value, _, _| sent.borrow_mut().push(value.clone()))
                .into_any_element()
        }
    });
    activate(cx);
    cx.update(|window, cx| handle.focus(window, cx));
    settle(cx);
    write(cx, "hello");
    press_settled(cx, "enter");
    assert_eq!(*sent.borrow(), ["hello"]);
    assert_eq!(changes.borrow().last().unwrap(), "");
}

#[gpui::test]
fn a_controlled_composer_leaves_its_message_to_its_caller(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    *log.value.borrow_mut() = Some("Hello".into());
    let cx = mount_whole_composer(cx, &log, |composer| composer);
    let (x, y) = center_of_label(cx, "Send");
    cx.simulate_click(point(px(x), px(y)), Modifiers::none());
    settle(cx);
    assert_eq!(*log.sent.borrow(), ["Hello"]);
    assert_eq!(*log.changes.borrow(), [""], "it asks to be emptied");
    assert_eq!(cx.update(|_, cx| log.handle.value(cx)), "Hello");
}

#[gpui::test]
fn a_disabled_composer_can_still_be_stopped(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let (stops, presses) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let (stopped, pressed) = (stops.clone(), presses.clone());
    let cx = mount_whole_composer(cx, &log, move |composer| {
        let (stopped, pressed) = (stopped.clone(), pressed.clone());
        composer
            .disabled(true)
            .stop_shown(true)
            .footer_action(
                Button::new("attach", "Attach")
                    .on_click(move |_, _, _| pressed.set(pressed.get() + 1)),
            )
            .on_stop(move |_, _, _| stopped.set(stopped.get() + 1))
    });
    for label in ["Attach", "Stop"] {
        let (x, y) = center_of_label(cx, label);
        cx.simulate_click(point(px(x), px(y)), Modifiers::none());
        settle(cx);
    }
    assert_eq!((presses.get(), stops.get()), (0, 1));
    write(cx, "text");
    assert!(log.changes.borrow().is_empty());
}

/// A conversation 300px high of 50px messages, as many as `count` says, each
/// painted in a color of its own.
fn mount_conversation<'a>(
    cx: &'a mut TestAppContext,
    count: &Rc<Cell<u32>>,
) -> &'a mut VisualTestContext {
    use gpui_asterism::{ChatLayout, ChatMessage, ChatMessageSender};
    let count = count.clone();
    mount(cx, move || {
        ChatLayout::new("chat", div().h(px(40.0)))
            .children((0..count.get()).map(|k| {
                ChatMessage::new(("message", k as usize), ChatMessageSender::Assistant)
                    .child(div().w(px(100.0)).h(px(50.0)).bg(message_color(k)))
            }))
            .into_any_element()
    })
}

fn message_color(k: u32) -> gpui::Rgba {
    gpui::rgb(0x00FF_0000 + k)
}

/// How far down the window message `k` starts.
fn message_top(cx: &mut VisualTestContext, k: u32) -> f32 {
    cx.update(|window, _| {
        let color = gpui::Background::from(gpui::Hsla::from(message_color(k)));
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .find(|quad| quad.background == color)
            .map(|quad| quad.bounds.origin.y.0 / scale)
            .unwrap_or_else(|| panic!("message {k} is out of view"))
    })
}

fn chat_frame(cx: &mut VisualTestContext) {
    wait(cx, 16);
    cx.update(|window, cx| {
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
    });
}

/// Frames enough for the conversation to come to rest.
fn chat_rests(cx: &mut VisualTestContext) {
    for _ in 0..150 {
        chat_frame(cx);
    }
}

fn add_message(cx: &mut VisualTestContext, count: &Cell<u32>) {
    count.set(count.get() + 1);
    cx.update(|window, _| window.refresh());
    chat_frame(cx);
}

fn scroll_chat(cx: &mut VisualTestContext, dy: f32) {
    cx.simulate_event(ScrollEvent {
        position: point(px(50.0), px(50.0)),
        delta: ScrollDelta::Pixels(point(px(0.0), px(dy))),
        ..Default::default()
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn a_conversation_opens_at_its_newest_message_and_follows(cx: &mut TestAppContext) {
    let count = Rc::new(Cell::new(10));
    let cx = mount_conversation(cx, &count);
    let rest = message_top(cx, 9);
    chat_rests(cx);
    assert_eq!(message_top(cx, 9), rest, "the first frame shows the end");

    add_message(cx, &count);
    assert!(
        message_top(cx, 9) > rest - 40.0,
        "it glides rather than jumps"
    );
    chat_rests(cx);
    assert_eq!(message_top(cx, 10), rest);

    cx.update(|_, cx| cx.set_reduce_motion(true));
    count.set(12);
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    assert_eq!(message_top(cx, 11), rest, "at once under reduced motion");
    assert!(!listed(cx, "Scroll to bottom"));
}

/// What `docs/guides.md` says of ids: accessibility panics on two alike.
#[gpui::test]
fn ids_only_differ_among_the_parts_of_one_parent(cx: &mut TestAppContext) {
    use gpui_asterism::{
        Avatar, ChatMessage, ChatMessageBubble, ChatMessageMetadata, ChatMessageSender,
        ChatMessageStatus, Timestamp,
    };
    let chosen = Rc::new(Cell::new(0));
    let choose = chosen.clone();
    let cx = mount_in_root(cx, move || {
        let message = |id: &'static str| {
            ChatMessage::new(id, ChatMessageSender::Assistant)
                .avatar(Avatar::new("avatar").name("Ada"))
                .child(
                    ChatMessageBubble::new()
                        .metadata(
                            ChatMessageMetadata::new("meta")
                                .timestamp(Timestamp::new("time", std::time::UNIX_EPOCH))
                                .status(ChatMessageStatus::Read),
                        )
                        .child("Hello"),
                )
        };
        let choose = choose.clone();
        div()
            .child(message("first"))
            .child(message("second"))
            .child(
                DropdownMenu::new("version")
                    .button(Button::new("version", "v2"))
                    .child(
                        DropdownMenuItem::new("v1")
                            .on_click(move |_, _, _| choose.set(choose.get() + 1)),
                    ),
            )
            .into_any_element()
    });
    activate(cx);
    click_label(cx, "v2");
    for _ in 0..3 {
        settle(cx);
    }
    click_label(cx, "v1");
    assert_eq!(chosen.get(), 1);
}

/// Message `k` of a long conversation, of a height and color of its own.
fn long_message(k: u32) -> gpui_asterism::ChatMessage {
    use gpui_asterism::{ChatMessage, ChatMessageSender};
    ChatMessage::new(k as usize, ChatMessageSender::Assistant).child(
        div()
            .w(px(100.0))
            .h(px(20.0 + (k * 7 % 50) as f32))
            .bg(message_color(k)),
    )
}

#[gpui::test]
fn virtual_messages_look_like_the_others(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatDensity, ChatMessageList};
    let build: [fn(ChatMessageList) -> ChatMessageList; 3] = [
        |list| list,
        |list| list.density(ChatDensity::Compact).align_top(true),
        |list| list.gap(SpacingStep::S6).child("Earlier"),
    ];
    let handle = ScrollHandle::new();
    let (style, is_virtual) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(false)));
    let cx = mount(cx, {
        let (handle, style, is_virtual) = (handle.clone(), style.clone(), is_virtual.clone());
        move || {
            let list = build[style.get()](ChatMessageList::new("messages"));
            let message = |k| long_message(k).child(div().size(px(8.0)).bg(gpui::green()));
            let list = if is_virtual.get() {
                list.virtual_messages(0..60_usize, move |k, _, _| message(k as u32))
            } else {
                list.children((0..60).map(message))
            };
            scrolled(&handle, list)
        }
    });
    for i in 0..build.len() {
        style.set(i);
        assert_virtual_rows_match(&format!("style {i}"), cx, &handle, &is_virtual);
    }
}

#[gpui::test]
fn a_virtual_conversation_follows_its_newest_message(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatLayout, ChatMessageList};
    let (count, is_virtual) = (Rc::new(Cell::new(40_u32)), Rc::new(Cell::new(false)));
    let cx = mount(cx, {
        let (count, is_virtual) = (count.clone(), is_virtual.clone());
        move || {
            let list = ChatMessageList::new("messages");
            let count = count.get();
            ChatLayout::new("chat", div().h(px(40.0)))
                .child(if is_virtual.get() {
                    list.virtual_messages(0..count as usize, |k, _, _| long_message(k as u32))
                } else {
                    list.children((0..count).map(long_message))
                })
                .into_any_element()
        }
    });
    chat_rests(cx);
    let rest = message_top(cx, 39);
    is_virtual.set(true);
    chat_rests(cx);
    assert_eq!(message_top(cx, 39), rest);

    // One of the same height, seven sevens later.
    count.set(89);
    chat_frame(cx);
    chat_rests(cx);
    let height = |k: u32| 20.0 + (k * 7 % 50) as f32;
    assert_eq!(message_top(cx, 88) + height(88), rest + height(39));

    // Read further up, new messages are told of and move nothing.
    scroll_chat(cx, 400.0);
    chat_rests(cx);
    let seen = |cx: &mut VisualTestContext| {
        let painted = shown(cx);
        let is_shown = |k: &u32| {
            let color = gpui::Background::from(gpui::Hsla::from(message_color(*k)));
            let color = format!("{color:?}");
            painted.iter().any(|paint| paint.contains(&color))
        };
        let messages: Vec<_> = (0..90).filter(is_shown).collect();
        let tops: Vec<_> = messages.iter().map(|k| message_top(cx, *k)).collect();
        (messages, tops)
    };
    let before = seen(cx);
    assert!(before.0.len() > 2 && !before.0.contains(&88), "{before:?}");
    count.set(90);
    chat_rests(cx);
    assert!(listed(cx, "New messages"));
    assert_eq!(seen(cx), before);
}

#[gpui::test]
fn a_virtual_conversation_builds_the_messages_needed(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatMessage, ChatMessageList, ChatMessageSender};
    let handle = ScrollHandle::new();
    let built = Rc::new(RefCell::new(BTreeSet::new()));
    let oldest = Rc::new(Cell::new(100_usize));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (handle, built) = (handle.clone(), built.clone());
        let (oldest, picks) = (oldest.clone(), picks.clone());
        move || {
            let (built, picks, oldest) = (built.clone(), picks.clone(), oldest.get());
            let list = ChatMessageList::new("messages").virtual_messages(
                oldest..200,
                move |index, _, _| {
                    let (k, picks) = (oldest + index, picks.clone());
                    built.borrow_mut().insert(k);
                    ChatMessage::new(k, ChatMessageSender::Assistant).child(
                        div().h(px(40.0 + (k % 3) as f32 * 20.0)).child(
                            Button::new("pick", format!("Pick {k}"))
                                .on_click(move |_, _, _| picks.borrow_mut().push(k)),
                        ),
                    )
                },
            );
            scrolled(&handle, list)
        }
    });
    let frame = |cx: &mut VisualTestContext| {
        built.borrow_mut().clear();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        built.borrow().iter().copied().collect::<Vec<_>>()
    };
    frame(cx);
    let first = frame(cx);
    assert_eq!((first[0], first[first.len() - 1]), (100, 199));
    assert!(first.len() < 10, "{first:?}");

    // The focused message stays, and works, however far it is scrolled.
    click_label(cx, "Pick 101");
    handle.set_offset(point(px(0.0), px(-3000.0)));
    frame(cx);
    let far = frame(cx);
    assert!(far[0] == 101 && far[1] > 120 && far.len() < 12, "{far:?}");
    press(cx, "enter");
    assert_eq!(*picks.borrow(), [101, 101]);

    // Older ones are measured once, and the others keep their heights.
    let height = handle.max_offset().y;
    oldest.set(90);
    let added = frame(cx);
    assert!((90..100).all(|k| added.contains(&k)), "{added:?}");
    let again = frame(cx);
    assert!(again.len() < 12, "{again:?}");
    let (gap, each) = (16.0, [40.0, 60.0, 80.0]);
    let more: f32 = (90..100).map(|k| each[k % 3] + gap).sum();
    assert_eq!(handle.max_offset().y - height, px(more));

    // A screen reader gets all of them.
    let pickable = nodes_with_role(cx, "Button");
    assert_eq!(pickable.len(), 110);
}

#[gpui::test]
fn messages_fade_out_under_the_composer_only_while_they_pass_behind_it(cx: &mut TestAppContext) {
    let count = Rc::new(Cell::new(10));
    let cx = mount_conversation(cx, &count);
    settle(cx);
    // Whether the page's color covers the 64px at the bottom, under the 36px
    // it fades in over.
    let veiled = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let page = gpui::Background::from(cx.tokens().color.background_body.hsla());
            let scale = window.scale_factor();
            window
                .rendered_scene()
                .quads
                .iter()
                .filter(|quad| quad.background == page)
                .map(|quad| quad.bounds.size.height.0 / scale)
                .any(|height| height == 64.0)
        })
    };
    assert!(!veiled(cx), "nothing is behind it at the bottom");
    cx.simulate_event(gpui::ScrollEvent {
        position: point(px(100.0), px(100.0)),
        delta: gpui::ScrollDelta::Pixels(point(px(0.0), px(120.0))),
        ..Default::default()
    });
    settle(cx);
    assert!(veiled(cx), "100px, the first 36 of them fading in");
}

#[gpui::test]
fn scrolling_up_leaves_a_conversation_where_it_is_until_its_button_is_pressed(
    cx: &mut TestAppContext,
) {
    let count = Rc::new(Cell::new(10));
    let cx = mount_conversation(cx, &count);
    chat_rests(cx);
    let rest = message_top(cx, 9);
    assert!(
        !listed(cx, "Scroll to bottom"),
        "hidden, it is out of reach"
    );

    scroll_chat(cx, 150.0);
    chat_rests(cx);
    assert!(listed(cx, "Scroll to bottom"));
    let held = message_top(cx, 5);
    add_message(cx, &count);
    chat_rests(cx);
    assert_eq!(message_top(cx, 5), held, "the reader keeps their place");
    assert!(listed(cx, "New messages") && !listed(cx, "Scroll to bottom"));

    let (x, y) = center_of_label(cx, "New messages");
    click(cx, x, y);
    chat_rests(cx);
    assert_eq!(message_top(cx, 10), rest);
    assert!(!listed(cx, "New messages") && !listed(cx, "Scroll to bottom"));
    add_message(cx, &count);
    chat_rests(cx);
    assert_eq!(message_top(cx, 11), rest, "it follows again");
}

/// A conversation 300px high of the messages from `first` to 40.
fn mount_history<'a>(
    cx: &'a mut TestAppContext,
    first: &Rc<Cell<u32>>,
    is_virtual: bool,
) -> &'a mut VisualTestContext {
    use gpui_asterism::{ChatLayout, ChatMessageList};
    let first = first.clone();
    let cx = mount(cx, move || {
        let first = first.get();
        let list = ChatMessageList::new("messages");
        let list = if is_virtual {
            list.virtual_messages(first as usize..40, move |k, _, _| {
                long_message(first + k as u32)
            })
        } else {
            list.children((first..40).map(long_message))
        };
        ChatLayout::new("chat", div().h(px(40.0)))
            .child(list)
            .into_any_element()
    });
    chat_rests(cx);
    cx
}

/// The messages in view and where each starts.
fn messages_in_view(cx: &mut VisualTestContext) -> Vec<(u32, f32)> {
    let colors: Vec<_> = (0..90).map(|k| (k, message_color(k))).collect();
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let quads = &window.rendered_scene().quads;
        let top = |color: gpui::Rgba| {
            let color = gpui::Background::from(gpui::Hsla::from(color));
            let quad = quads.iter().find(|quad| quad.background == color)?;
            Some(quad.bounds.origin.y.0 / scale)
        };
        colors
            .into_iter()
            .filter_map(|(k, color)| Some((k, top(color)?)))
            .collect()
    })
}

#[gpui::test]
fn older_messages_leave_the_ones_being_read_in_place(cx: &mut TestAppContext) {
    for is_virtual in [false, true] {
        let first = Rc::new(Cell::new(20));
        let cx = mount_history(cx, &first, is_virtual);
        scroll_chat(cx, 200.0);
        chat_rests(cx);
        let before = messages_in_view(cx);
        assert!(before.len() > 2, "{before:?}");

        // In the very frame that adds them, and after.
        first.set(10);
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        assert_eq!(messages_in_view(cx), before, "virtual: {is_virtual}");
        chat_rests(cx);
        assert_eq!(messages_in_view(cx), before);
        first.set(15);
        chat_rests(cx);
        assert_eq!(messages_in_view(cx), before, "and as some go");
    }
}

#[gpui::test]
fn older_messages_leave_a_wheel_step_on_its_way(cx: &mut TestAppContext) {
    let step = |cx: &mut VisualTestContext| {
        cx.simulate_event(ScrollEvent {
            position: point(px(50.0), px(50.0)),
            delta: ScrollDelta::Lines(point(0.0, 6.0)),
            ..Default::default()
        });
        chat_frame(cx);
        chat_frame(cx);
    };
    let first = Rc::new(Cell::new(10));
    let cx = mount_history(cx, &first, false);
    step(cx);
    chat_rests(cx);
    let landed = messages_in_view(cx);

    let first = Rc::new(Cell::new(20));
    let cx = mount_history(cx, &first, false);
    step(cx);
    assert_ne!(messages_in_view(cx), landed, "it is still gliding");
    first.set(10);
    chat_rests(cx);
    assert_eq!(messages_in_view(cx), landed);
}

#[gpui::test]
fn space_in_a_message_is_for_the_control_in_it(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatLayout, ChatMessage, ChatMessageList, ChatMessageSender};
    let (text, presses) = (
        Rc::new(RefCell::new(SharedString::default())),
        Rc::new(Cell::new(0)),
    );
    let cx = mount_in_root(cx, {
        let (text, presses) = (text.clone(), presses.clone());
        move || {
            let (typed, presses) = (text.clone(), presses.clone());
            let last = ChatMessage::new("last", ChatMessageSender::Assistant)
                .child(Button::new("copy", "Copy").on_click(move |_, _, _| {
                    presses.set(presses.get() + 1);
                }))
                .child(
                    TextInput::new("edit", "Edit")
                        .value(text.borrow().clone())
                        .on_change(move |value, _, _| *typed.borrow_mut() = value.clone()),
                );
            div()
                .h(px(300.0))
                .child(
                    ChatLayout::new("chat", div().h(px(40.0))).child(
                        ChatMessageList::new("messages")
                            .children((0..20).map(long_message))
                            .child(last),
                    ),
                )
                .into_any_element()
        }
    });
    activate(cx);
    chat_rests(cx);
    let rest = messages_in_view(cx);
    let (x, y) = center_of_label(cx, "Edit");
    click(cx, x, y);
    cx.simulate_keystrokes("a space b");
    assert_eq!(text.borrow().as_ref(), "a b");
    press(cx, "shift-tab");
    press(cx, "space");
    chat_rests(cx);
    assert_eq!(presses.get(), 1);
    assert_eq!(messages_in_view(cx), rest);
    // From the list itself it scrolls.
    press(cx, "shift-tab");
    press(cx, "shift-space");
    chat_rests(cx);
    assert_ne!(messages_in_view(cx), rest);
}

#[gpui::test]
fn space_in_a_scrolling_sheet_or_area_is_typed(cx: &mut TestAppContext) {
    let text = Rc::new(RefCell::new(SharedString::default()));
    let in_sheet = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let (text, in_sheet) = (text.clone(), in_sheet.clone());
        move || {
            let typed = text.clone();
            let input = TextInput::new("note", "Note")
                .value(text.borrow().clone())
                .on_change(move |value, _, _| *typed.borrow_mut() = value.clone());
            let tall = div().flex_none().h(px(3000.0));
            if in_sheet.get() {
                gpui_asterism::BottomSheet::new("sheet", "Sheet")
                    .open(true)
                    .child(input)
                    .child(tall)
                    .into_any_element()
            } else {
                div()
                    .h(px(200.0))
                    .child(ScrollableArea::new("area", "Area").child(input).child(tall))
                    .into_any_element()
            }
        }
    });
    activate(cx);
    for sheet in [false, true] {
        in_sheet.set(sheet);
        *text.borrow_mut() = SharedString::default();
        cx.update(|window, _| window.refresh());
        settle_layers(cx);
        let (x, y) = center_of_label(cx, "Note");
        click(cx, x, y);
        cx.simulate_keystrokes("a space b");
        assert_eq!(text.borrow().as_ref(), "a b", "in a sheet: {sheet}");
    }
}

#[gpui::test]
fn scrolling_back_to_the_end_follows_a_conversation_again(cx: &mut TestAppContext) {
    let count = Rc::new(Cell::new(10));
    let cx = mount_conversation(cx, &count);
    chat_rests(cx);
    let rest = message_top(cx, 9);

    scroll_chat(cx, 60.0);
    chat_rests(cx);
    assert_eq!(message_top(cx, 9), rest + 60.0);
    assert!(!listed(cx, "Scroll to bottom"), "the end is still close");
    scroll_chat(cx, -60.0);
    chat_rests(cx);
    add_message(cx, &count);
    chat_rests(cx);
    assert_eq!(message_top(cx, 10), rest);
}

fn write(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_input(text);
    settle(cx);
}

fn paste_text(cx: &mut VisualTestContext, text: &str) {
    let item = ClipboardItem::new_string(text.to_owned());
    cx.update(|_, cx| cx.write_to_clipboard(item));
    press_settled(
        cx,
        if cfg!(target_os = "macos") {
            "cmd-v"
        } else {
            "ctrl-v"
        },
    );
}

fn listed(cx: &mut VisualTestContext, name: &str) -> bool {
    accessibility_nodes(cx).iter().any(|(node, _)| node == name)
}

fn people() -> gpui_asterism::ChatComposerTrigger {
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

#[gpui::test]
fn a_composer_input_sends_on_enter_and_recalls_what_it_sent(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_composer(cx, &log, |input| input);
    press_settled(cx, "enter");
    write(cx, "  ");
    press_settled(cx, "enter");
    assert!(log.sent.borrow().is_empty(), "nothing but space to send");

    write(cx, "one");
    press_settled(cx, "shift-enter");
    write(cx, "two ");
    assert_eq!(log.last(), "  one\ntwo ");
    press_settled(cx, "enter");
    assert_eq!(*log.sent.borrow(), ["one\ntwo"]);
    assert_eq!(log.last(), "", "it empties");

    write(cx, "three");
    press_settled(cx, "enter");
    write(cx, "draft");
    press_settled(cx, "up");
    assert_eq!(log.last(), "draft", "the caret is not at the start");
    press_settled(cx, "home");
    press_settled(cx, "up");
    assert_eq!(log.last(), "three");
    press_settled(cx, "up");
    assert_eq!(log.last(), "one\ntwo", "selected whole, so it goes on");
    press_settled(cx, "up");
    assert_eq!(log.last(), "one\ntwo", "the first stays");
    press_settled(cx, "down");
    press_settled(cx, "down");
    assert_eq!(log.last(), "draft", "and back to the draft");
    write(cx, "x");
    assert_eq!(log.last(), "x", "a recalled text is selected");
}

#[gpui::test]
fn a_composer_input_shows_the_value_it_is_given(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    *log.value.borrow_mut() = Some("Hi @ada there".into());
    let cx = mount_composer(cx, &log, |input| input.trigger(people()));
    assert!(log.changes.borrow().is_empty(), "showing it is no edit");
    let value = |cx: &mut VisualTestContext| cx.update(|_, cx| log.handle.value(cx));
    assert_eq!(value(cx), "Hi @ada there");
    write(cx, "!");
    assert_eq!(*log.changes.borrow(), ["Hi @ada there!"]);
    assert_eq!(value(cx), "Hi @ada there", "the edit was refused");

    *log.value.borrow_mut() = Some("@ada".into());
    settle(cx);
    assert_eq!(value(cx), "@ada");
    press_settled(cx, "backspace");
    assert_eq!(log.last(), "", "a chip goes in one piece");

    *log.value.borrow_mut() = Some("  ".into());
    settle(cx);
    write(cx, "a");
    assert_eq!(log.last(), "  a");
}

#[gpui::test]
fn a_composer_menu_filters_and_inserts_a_chip(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_composer(cx, &log, |input| input.trigger(people()));
    write(cx, "me@");
    assert!(!listed(cx, "People"), "a trigger starts a word");
    write(cx, " @");
    assert!(listed(cx, "People") && listed(cx, "Grace Hopper"));
    write(cx, "a");
    press_settled(cx, "down");
    write(cx, "l");
    assert!(listed(cx, "Alan Turing") && !listed(cx, "Grace Hopper"));
    press_settled(cx, "enter");
    assert!(!listed(cx, "People"));
    assert!(log.sent.borrow().is_empty(), "Enter chose and did not send");
    assert_eq!(log.last(), "me@ @alan\u{a0}");
    press_settled(cx, "backspace");
    assert_eq!(log.last(), "me@ ", "the chip and its space go together");

    write(cx, "@");
    press_settled(cx, "up");
    press_settled(cx, "tab");
    assert_eq!(log.last(), "me@ @grace\u{a0}", "the highlight goes around");
}

#[gpui::test]
fn a_composer_menu_closes_on_escape_and_chooses_by_pointer(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_composer(cx, &log, |input| input.trigger(people()));
    write(cx, "@");
    press_settled(cx, "escape");
    assert!(!listed(cx, "People"));
    write(cx, "a");
    assert!(!listed(cx, "People"), "closed while the word goes on");
    write(cx, " @");
    assert!(listed(cx, "People"));
    write(cx, "zzz");
    assert!(listed(cx, "People"), "it says that nothing matches");
    press_settled(cx, "backspace");
    press_settled(cx, "backspace");
    press_settled(cx, "backspace");
    assert_eq!(log.last(), "@a @");
    assert!(listed(cx, "Grace Hopper"));

    let grace = center_of_label(cx, "Grace Hopper");
    click(cx, grace.0, grace.1);
    settle(cx);
    assert_eq!(log.last(), "@a @grace\u{a0}");
    write(cx, "hi");
    assert_eq!(log.last(), "@a @grace\u{a0}hi", "the text kept the focus");

    write(cx, " @");
    assert!(listed(cx, "People"));
    click(cx, 280.0, 290.0);
    settle(cx);
    assert!(!listed(cx, "People"), "a press outside closes it");
}

#[gpui::test]
fn a_composer_menu_waits_for_a_window_that_is_left(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_composer(cx, &log, |input| input.trigger(people()));
    write(cx, "@");
    cx.deactivate_window();
    settle(cx);
    activate(cx);
    settle(cx);
    assert!(listed(cx, "People"));

    // Closed by Escape, it stays closed for that word after focus returns.
    write(cx, "a");
    press_settled(cx, "escape");
    cx.update(|window, cx| window.blur(cx));
    settle(cx);
    let handle = log.handle.clone();
    cx.update(|window, cx| handle.focus(window, cx));
    settle(cx);
    write(cx, "d");
    assert_eq!(log.last(), "@ad");
    assert!(!listed(cx, "People"));
    // Without Escape, leaving the input closes it.
    write(cx, " @");
    assert!(listed(cx, "People"));
    cx.update(|window, cx| window.blur(cx));
    settle(cx);
    assert!(!listed(cx, "People"));
}

#[gpui::test]
fn a_chip_put_before_text_goes_with_its_space(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_composer(cx, &log, |input| input);
    write(cx, "hello world");
    for _ in 0.."world".len() {
        press_settled(cx, "left");
    }
    let handle = log.handle.clone();
    let insert = |cx: &mut VisualTestContext| {
        let token = gpui_asterism::ChatComposerToken::new("@ada", "Ada");
        let id = cx.update(|window, cx| handle.insert_token(token, window, cx));
        settle(cx);
        assert_eq!(log.last(), "hello @ada\u{a0}world");
        id.expect("a chip")
    };
    insert(cx);
    press_settled(cx, "backspace");
    assert_eq!(log.last(), "hello world");
    let id = insert(cx);
    cx.update(|window, cx| handle.expand_token(&id, window, cx));
    settle(cx);
    assert_eq!(log.last(), "hello @adaworld");
}

#[gpui::test]
fn a_composer_search_waits_and_drops_older_answers(cx: &mut TestAppContext) {
    use gpui_asterism::ChatComposerTrigger;
    let log = ComposerLog::default();
    let cx = mount_composer(cx, &log, |input| {
        input.trigger(ChatComposerTrigger::new('/', slow_search(600), |item| {
            format!("/{} ", item.id())
        }))
    });
    write(cx, "/");
    assert!(listed(cx, "Searching\u{2026}"));
    press_settled(cx, "enter");
    assert_eq!(*log.sent.borrow(), ["/"], "nothing to choose yet");

    write(cx, "/b");
    wait(cx, 150);
    write(cx, "e");
    wait(cx, 150);
    wait(cx, 300);
    settle(cx);
    assert!(listed(cx, "Found be") && !listed(cx, "Searching\u{2026}"));
    wait(cx, 1000);
    settle(cx);
    assert!(!listed(cx, "Found b"), "the older answer is dropped");
    press_settled(cx, "enter");
    assert_eq!(log.last(), "/be ");
}

#[gpui::test]
fn a_composer_input_turns_a_long_paste_into_a_chip(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let ids = Rc::new(RefCell::new(None));
    let cx = mount_composer(cx, &log, |input| {
        input.on_paste(|text, _, _| text.as_ref() == "mine")
    });
    paste_text(cx, "mine");
    assert_eq!(log.last(), "", "the caller dealt with it");
    paste_text(cx, "a\r\nb");
    assert_eq!(log.last(), "a\nb");

    let long = "line\n".repeat(41);
    paste_text(cx, &long);
    assert_eq!(log.last(), format!("a\nb{long}\u{a0}"));
    press_settled(cx, "backspace");
    assert_eq!(log.last(), "a\nb", "it is one chip");

    let token = gpui_asterism::ChatComposerToken::new(long.clone(), "Notes");
    let handle = log.handle.clone();
    cx.update(|window, cx| *ids.borrow_mut() = handle.insert_token(token, window, cx));
    settle(cx);
    let id = ids.borrow().clone().expect("a chip");
    cx.update(|window, cx| handle.expand_token(&id, window, cx));
    settle(cx);
    assert_eq!(
        log.last(),
        format!("a\nb{long}"),
        "as text, without its space"
    );
    press_settled(cx, "backspace");
    assert_eq!(log.last(), format!("a\nb{}", long.trim_end()));
}

#[gpui::test]
fn typing_goes_on_after_a_pasted_text_is_expanded_from_its_preview(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_composer(cx, &log, |input| input);
    let long = "line ".repeat(60);
    paste_text(cx, &long);
    settle(cx);
    // The chip starts the input, 200px down.
    hover(cx, 24.0, 210.0);
    settle_layers(cx);
    let (x, y) = center_of_label(cx, "Expand");
    click(cx, x, y);
    settle_layers(cx);
    write(cx, "!");
    assert_eq!(log.last(), format!("{long}!"));
}

#[gpui::test]
fn a_disabled_composer_input_takes_no_edits(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_composer(cx, &log, |input| input.disabled(true).trigger(people()));
    write(cx, "@a");
    press_settled(cx, "enter");
    paste_text(cx, "text");
    let handle = log.handle.clone();
    cx.update(|window, cx| handle.insert_text("text", window, cx));
    settle(cx);
    assert!(log.changes.borrow().is_empty() && log.sent.borrow().is_empty());
    assert!(!listed(cx, "People"));
}

#[gpui::test]
fn a_composer_input_reports_keys_and_files(cx: &mut TestAppContext) {
    use gpui_asterism::ChatComposerFile;
    let log = ComposerLog::default();
    let files = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_composer(cx, &log, {
        let files = files.clone();
        move |input| {
            let files = files.clone();
            input
                .on_key_down(|key, _, _| key.key == "enter" && !key.modifiers.control)
                .on_files(move |dropped, _, _| {
                    files
                        .borrow_mut()
                        .extend(dropped.iter().map(|file| match file {
                            ChatComposerFile::Path(path) => path.display().to_string(),
                            ChatComposerFile::Image(_) => "image".to_owned(),
                        }));
                })
        }
    });
    write(cx, "hello");
    press_settled(cx, "enter");
    assert!(log.sent.borrow().is_empty(), "the caller took the key");
    press_settled(cx, "ctrl-enter");
    assert_eq!(*log.sent.borrow(), ["hello"]);

    let at = point(px(40.0), px(212.0));
    let paths = gpui::ExternalPaths(vec![std::path::PathBuf::from("notes.txt")].into());
    cx.simulate_event(gpui::FileDropEvent::Entered {
        position: at,
        paths,
    });
    cx.simulate_event(gpui::FileDropEvent::Submit { position: at });
    settle(cx);
    let image = gpui::Image::from_bytes(gpui::ImageFormat::Png, vec![1]);
    cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_image(&image)));
    press_settled(
        cx,
        if cfg!(target_os = "macos") {
            "cmd-v"
        } else {
            "ctrl-v"
        },
    );
    assert_eq!(*files.borrow(), ["notes.txt", "image"]);
    assert_eq!(log.last(), "", "files leave the text as it is");
}

#[gpui::test]
fn a_send_button_sends_once_enabled_and_stops_an_answer(cx: &mut TestAppContext) {
    use gpui_asterism::ChatSendButton;
    let log = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let log = log.clone();
        move || {
            let button = |id: &'static str| {
                let (sent, stopped) = (log.clone(), log.clone());
                ChatSendButton::new(id)
                    .on_send(move |_, _, _| sent.borrow_mut().push((id, "send")))
                    .on_stop(move |_, _, _| stopped.borrow_mut().push((id, "stop")))
            };
            div()
                .flex()
                .child(button("empty"))
                .child(button("ready").disabled(false))
                .child(button("answering").stop_shown(true))
                .into_any_element()
        }
    });
    let names: Vec<_> = accessibility_nodes(cx)
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| name == "Send" || name == "Stop")
        .collect();
    assert_eq!(names, ["Send", "Send", "Stop"]);
    // Astryx's medium buttons are 32px wide.
    for x in [16.0, 48.0, 80.0] {
        click(cx, x, 16.0);
    }
    assert_eq!(*log.borrow(), [("ready", "send"), ("answering", "stop")]);
}

#[gpui::test]
fn a_comment_pin_opens_on_press_and_a_disabled_one_keeps_its_tab_stop(cx: &mut TestAppContext) {
    let opened = Rc::new(Cell::new(0));
    let resolved = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let (opened, resolved) = (opened.clone(), resolved.clone());
        move || {
            let (opened, resolved) = (opened.clone(), resolved.clone());
            let ada = CommentUser::new("ada", "Ada Lovelace");
            div()
                .flex()
                .gap_2()
                .child(
                    CommentPin::new("open", "Open comment from Ada", [ada.clone()])
                        .unread_count(1)
                        .on_click(move |_, _, _| opened.set(opened.get() + 1)),
                )
                .child(
                    CommentPin::new("resolved", "Resolved comment from Ada", [ada])
                        .thread_count(2)
                        .disabled(true)
                        .on_click(move |_, _, _| resolved.set(resolved.get() + 1)),
                )
                .into_any_element()
        }
    });

    let pin = center_of_label(cx, "Open comment from Ada");
    click(cx, pin.0, pin.1);
    assert_eq!(opened.get(), 1);
    let disabled = center_of_label(cx, "Resolved comment from Ada");
    click(cx, disabled.0, disabled.1);
    assert_eq!(resolved.get(), 0, "a disabled pin ignores the pointer");

    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(opened.get(), 2, "Enter presses the focused pin");
    press(cx, "tab");
    assert!(
        cx.update(|window, cx| window.focused(cx).is_some()),
        "Tab reaches the disabled pin"
    );
    press(cx, "space");
    press(cx, "enter");
    assert_eq!(resolved.get(), 0, "nor does the keyboard activate it");
    assert_eq!(opened.get(), 2);
}

/// The left edges of the quads painted in `color`, in window pixels.
fn columns_of(cx: &mut VisualTestContext, color: gpui_asterism::Hsla) -> Vec<f32> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let mut xs: Vec<f32> = window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.background == gpui::Background::from(color))
            .map(|q| (q.bounds.origin.x.0 / scale).round())
            .collect();
        xs.sort_by(f32::total_cmp);
        xs.dedup();
        xs
    })
}

#[gpui::test]
fn a_responsive_grid_reflows_with_its_width(cx: &mut TestAppContext) {
    let width = Rc::new(Cell::new(300.0f32));
    let tile: gpui_asterism::Hsla = gpui_asterism::rgb(0x00ff_0000).into();
    let cx = mount(cx, {
        let width = width.clone();
        move || {
            div()
                .w(px(width.get()))
                .child(
                    Grid::new("tiles")
                        .columns(GridColumns::min_width(100.0))
                        .children((0..4).map(|_| div().h(px(20.0)).bg(tile))),
                )
                .into_any_element()
        }
    });
    // The first frame measures the grid; the next counts its columns.
    assert_eq!(columns_of(cx, tile), [0.0, 100.0, 200.0]);

    width.set(250.0);
    columns_of(cx, tile);
    assert_eq!(columns_of(cx, tile), [0.0, 125.0], "two 100px tracks fit");

    width.set(80.0);
    columns_of(cx, tile);
    assert_eq!(
        columns_of(cx, tile),
        [0.0],
        "one track shrinks to a grid narrower than it"
    );
}
#[gpui::test]
fn an_outline_follows_the_scroll_and_scrolls_to_a_clicked_heading(cx: &mut TestAppContext) {
    let page = gpui::ScrollHandle::new();
    let log = Rc::new(RefCell::new(Vec::<String>::new()));
    let cx = mount(cx, {
        let (page, log) = (page.clone(), log.clone());
        move || {
            let sections = [
                ("a", "Alpha"),
                ("b", "Beta"),
                ("c", "Gamma"),
                ("d", "Delta"),
            ];
            let (change, start, end) = (log.clone(), log.clone(), log.clone());
            let mut items = sections
                .iter()
                .enumerate()
                .map(|(ix, &(id, label))| OutlineItem::new(id, label, 2).target(ix))
                .collect::<Vec<_>>();
            items.insert(1, OutlineItem::new("e", "Missing", 2));
            div()
                .flex()
                .child(
                    div()
                        .id("article")
                        .w(px(150.0))
                        .h(px(120.0))
                        .overflow_y_scroll()
                        .track_scroll(&page)
                        .children(sections.map(|_| div().h(px(60.0)))),
                )
                .child(
                    div().w(px(150.0)).child(
                        Outline::new("toc", items)
                            .scroll_handle(&page)
                            .on_active_id_change(move |id, _, _| {
                                change.borrow_mut().push(format!("active {id}"));
                            })
                            .on_navigate_start(move |id, _, _| {
                                start.borrow_mut().push(format!("start {id}"));
                            })
                            .on_navigate_end(move |id, _, _| {
                                end.borrow_mut().push(format!("end {id}"));
                            }),
                    ),
                )
                .into_any_element()
        }
    });
    let wheel = |cx: &mut VisualTestContext, dy: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(50.0), px(50.0)),
            delta: ScrollDelta::Pixels(point(px(0.0), px(dy))),
            ..Default::default()
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    };
    let take = |log: &Rc<RefCell<Vec<String>>>| log.borrow_mut().drain(..).collect::<Vec<_>>();
    cx.run_until_parked();
    assert!(take(&log).is_empty(), "the first heading starts active");

    wheel(cx, -60.0);
    assert_eq!(
        take(&log),
        ["active b"],
        "the second heading reached the top"
    );
    wheel(cx, -30.0);
    assert!(take(&log).is_empty(), "the third has not");
    wheel(cx, -30.0);
    assert_eq!(
        take(&log),
        ["active d"],
        "at the end of the scroll the last heading is active"
    );

    let (x, y) = center_of_label(cx, "Beta");
    click(cx, x, y);
    settle(cx);
    wait(cx, 60);
    settle(cx);
    let midway = f32::from(page.offset().y);
    assert!((-119.0..-61.0).contains(&midway), "on its way: {midway}");
    assert_eq!(take(&log), ["start b"], "nothing is marked on the way");
    wait(cx, 500);
    settle(cx);
    assert_eq!(
        f32::from(page.offset().y),
        -60.0,
        "Beta's heading lands at the top"
    );
    assert_eq!(take(&log), ["active b", "end b"]);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    assert!(
        take(&log).is_empty(),
        "the landed scroll keeps the clicked heading active"
    );

    let (x, y) = center_of_label(cx, "Delta");
    click(cx, x, y);
    settle(cx);
    wait(cx, 60);
    settle(cx);
    wheel(cx, 200.0);
    settle(cx);
    assert_eq!(page.offset().y, px(0.0), "the wheel takes over");
    assert_eq!(take(&log), ["start d", "end d", "active a"]);

    let (x, y) = center_of_label(cx, "Missing");
    click(cx, x, y);
    settle(cx);
    assert!(take(&log).is_empty(), "no heading, nowhere to go");

    let (x, y) = center_of_label(cx, "Alpha");
    let (delta_x, delta_y) = center_of_label(cx, "Delta");
    page.set_offset(point(px(0.0), px(-60.0)));
    settle(cx);
    take(&log);
    click(cx, x, y);
    settle(cx);
    click(cx, delta_x, delta_y);
    settle(cx);
    assert_eq!(take(&log), ["start a", "end a", "start d"]);
    wait(cx, 500);
    settle(cx);
    assert_eq!(
        f32::from(page.offset().y),
        -120.0,
        "a heading near the end scrolls as far as the scroll goes"
    );
    assert_eq!(take(&log), ["active d", "end d"]);

    cx.update(|_, cx| cx.set_reduce_motion(true));
    click(cx, x, y);
    assert_eq!(page.offset().y, px(0.0), "at once with reduced motion");
    assert_eq!(take(&log), ["start a", "active a", "end a"]);
}

/// An outline read from a Markdown source follows the document's headings,
/// as they come, and links in the text scroll to them.
#[gpui::test]
fn an_outline_follows_the_headings_of_a_markdown(cx: &mut TestAppContext) {
    const START: &str = "# Alpha\n\nTo [Gamma](#gamma) or [nowhere](#delta).";
    const WHOLE: &str = "# Alpha\n\nTo [Gamma](#gamma) or [nowhere](#delta).\n\n\
                         one\n\ntwo\n\nthree\n\n# Beta\n\none\n\ntwo\n\nthree\n\n> # Quoted\n\n\
                         # Gamma\n\none\n\ntwo\n\nthree\n\nfour\n\nfive\n\nsix\n\nseven";
    let headings = gpui_asterism::MarkdownHeadings::new(&ScrollHandle::new());
    let scroll = headings.scroll_handle().clone();
    let source = Rc::new(Cell::new(START));
    let active = Rc::new(RefCell::new(String::new()));
    let cx = mount_in_root(cx, {
        let (source, active) = (source.clone(), active.clone());
        move || {
            let active = active.clone();
            div()
                .flex()
                .child(
                    ScrollableArea::new("article", "Article")
                        .scroll_handle(headings.scroll_handle())
                        .width(px(150.0))
                        .height(px(120.0))
                        .child(Markdown::new("doc", source.get()).headings(&headings)),
                )
                .child(
                    div().w(px(140.0)).child(
                        Outline::new("toc", OutlineItem::from_markdown(source.get()))
                            .headings(&headings)
                            .on_active_id_change(move |id, _, _| {
                                *active.borrow_mut() = id.to_string();
                            }),
                    ),
                )
                .into_any_element()
        }
    });
    settle(cx);
    source.set(WHOLE);
    cx.update(|window, _| window.refresh());
    settle(cx);
    settle(cx);
    assert_eq!(*active.borrow(), "", "the first is still active");

    let (x, y) = center_of_label(cx, "Beta");
    click(cx, x, y);
    settle(cx);
    wait(cx, 1000);
    settle(cx);
    assert_eq!(*active.borrow(), "beta");
    let beta = f32::from(scroll.offset().y);
    assert!(beta < -50.0, "it scrolled there: {beta}");

    scroll.set_offset(point(px(0.0), px(beta + 5.0)));
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(*active.borrow(), "alpha", "not quite at its heading");

    scroll.set_offset(point(px(0.0), px(0.0)));
    cx.update(|window, _| window.refresh());
    settle(cx);
    activate(cx);
    // The outline's last item, the article, then the links of its text.
    for _ in 0..4 {
        press(cx, "tab");
    }
    press(cx, "enter");
    settle(cx);
    assert_eq!(scroll.offset().y, px(0.0), "no heading has this id");
    press(cx, "shift-tab");
    press(cx, "enter");
    settle(cx);
    assert_eq!(*active.borrow(), "gamma");
    assert!(f32::from(scroll.offset().y) < beta);
    assert_eq!(cx.opened_url(), None);
}

#[gpui::test]
fn a_mouse_wheel_step_glides_where_a_touchpad_follows_at_once(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        ScrollableArea::new("area", "Area")
            .height(px(90.0))
            .children((0..10).map(|k| {
                div()
                    .h(px(30.0))
                    .bg(gpui::rgb(0xFF0000 + k))
                    .into_any_element()
            }))
            .into_any_element()
    });
    let scrolled = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            let scene = window.rendered_scene();
            (0..10)
                .find_map(|k| {
                    let color = gpui::Background::from(gpui::Hsla::from(gpui::rgb(0xFF0000 + k)));
                    scene
                        .quads
                        .iter()
                        .find(|q| q.background == color)
                        .map(|q| 30.0 * k as f32 - q.bounds.origin.y.0 / scale)
                })
                .expect("a row shows")
        })
    };
    let wheel = |cx: &mut VisualTestContext, delta: ScrollDelta| {
        cx.simulate_event(ScrollEvent {
            position: point(px(20.0), px(45.0)),
            delta,
            ..Default::default()
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
    };
    let frame_after = |cx: &mut VisualTestContext, ms: u64| {
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            window.draw(cx).clear(cx);
        });
    };
    cx.update(|_, cx| cx.set_reduce_motion(true));
    wheel(cx, ScrollDelta::Lines(point(0.0, -1.0)));
    let step = scrolled(cx);
    assert!(step > 0.0, "under reduced motion a step jumps");
    cx.update(|_, cx| cx.set_reduce_motion(false));

    wheel(cx, ScrollDelta::Lines(point(0.0, -1.0)));
    assert_eq!(scrolled(cx), step, "a wheel step does not jump");
    frame_after(cx, 50);
    let partway = scrolled(cx);
    assert!(
        partway > step && partway < 2.0 * step,
        "it glides: {partway} between {step} and {}",
        2.0 * step
    );
    // A second step adds to where the first was going.
    wheel(cx, ScrollDelta::Lines(point(0.0, -1.0)));
    for _ in 0..10 {
        frame_after(cx, 20);
    }
    assert_eq!(
        scrolled(cx),
        3.0 * step,
        "it lands where both steps sent it"
    );

    wheel(cx, ScrollDelta::Pixels(point(px(0.0), px(-10.0))));
    assert_eq!(
        scrolled(cx),
        3.0 * step + 10.0,
        "a touchpad moves it at once"
    );
    for _ in 0..10 {
        frame_after(cx, 20);
    }
    assert_eq!(scrolled(cx), 3.0 * step + 10.0, "one move does not coast");

    // macOS and Windows send a touchpad's momentum themselves.
    if cfg!(not(target_os = "linux")) {
        return;
    }
    let swipe = |cx: &mut VisualTestContext, by: f32| {
        for _ in 0..4 {
            wheel(cx, ScrollDelta::Pixels(point(px(0.0), px(by))));
            frame_after(cx, 8);
        }
        scrolled(cx)
    };
    let coast = |cx: &mut VisualTestContext| {
        for _ in 0..150 {
            frame_after(cx, 20);
        }
        scrolled(cx)
    };
    let top = |cx: &mut VisualTestContext| {
        wheel(cx, ScrollDelta::Pixels(point(px(0.0), px(1000.0))));
        coast(cx);
        assert_eq!(scrolled(cx), 0.0);
    };
    top(cx);
    let lifted = swipe(cx, -2.0);
    assert!(
        (8.0..9.0).contains(&lifted),
        "the content follows the fingers: {lifted}"
    );
    let ended = coast(cx);
    assert!(
        ended > lifted + 20.0 && ended < 200.0,
        "a lifted swipe coasts: {ended}"
    );

    top(cx);
    swipe(cx, -0.25);
    assert_eq!(coast(cx), 1.0, "a slow swipe ends where the fingers do");

    top(cx);
    swipe(cx, -2.0);
    frame_after(cx, 30);
    frame_after(cx, 30);
    let moving = scrolled(cx);
    assert!(moving > 8.0);
    cx.simulate_mouse_down(
        point(px(20.0), px(45.0)),
        gpui::MouseButton::Left,
        gpui::Modifiers::default(),
    );
    assert_eq!(coast(cx), moving, "a press ends the coast");

    top(cx);
    swipe(cx, -20.0);
    assert_eq!(coast(cx), 210.0, "a coast ends where the content does");

    top(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    let lifted = swipe(cx, -2.0);
    assert_eq!(coast(cx), lifted, "reduced motion takes the coast away");
}
/// Shows `build`'s element in a window that already drew without it, as
/// opening a page does, then runs only the frames components ask for.
fn reveal(
    cx: &mut TestAppContext,
    build: impl Fn() -> AnyElement + 'static,
) -> &mut VisualTestContext {
    let shown = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let shown = shown.clone();
        move || {
            if shown.get() {
                build()
            } else {
                div().into_any_element()
            }
        }
    });
    shown.set(true);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        for _ in 0..4 {
            if window.simulate_next_frame(cx) == 0 {
                break;
            }
            window.draw(cx).clear(cx);
        }
    });
    cx
}

#[gpui::test]
fn measured_layouts_correct_their_first_frame_without_another_event(cx: &mut TestAppContext) {
    let tile: gpui_asterism::Hsla = gpui_asterism::rgb(0x00ff_0000).into();
    let grid = reveal(cx, move || {
        div()
            .w(px(300.0))
            .child(
                Grid::new("tiles")
                    .columns(GridColumns::min_width(100.0))
                    .children((0..4).map(|_| div().h(px(20.0)).bg(tile))),
            )
            .into_any_element()
    });
    let columns = grid.update(|window, _| {
        let scale = window.scale_factor();
        let mut xs: Vec<f32> = window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.background == gpui::Background::from(tile))
            .map(|q| (q.bounds.origin.x.0 / scale).round())
            .collect();
        xs.sort_by(f32::total_cmp);
        xs.dedup();
        xs
    });
    assert_eq!(columns, [0.0, 100.0, 200.0]);

    let form = reveal(cx, || {
        FormLayout::new("form")
            .direction(FormLayoutDirection::HorizontalLabels)
            .child(TextInput::new("name", "Name"))
            .child(TextInput::new("address", "Mailing address"))
            .into_any_element()
    });
    let controls: Vec<f32> = form.update(|window, _| {
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.border_widths.left.0 > 0.0)
            .map(|q| q.bounds.origin.x.0 / scale)
            .collect()
    });
    assert!(
        !controls.is_empty() && controls.iter().all(|&x| x > 100.0),
        "controls past the longer label: {controls:?}"
    );
}
/// The scrims an overlay paints: quads in the theme's overlay color.
fn scrims(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scrim = cx.tokens().color.overlay.hsla();
        window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.background == scrim.into())
            .count()
    })
}

#[gpui::test]
fn an_overlay_on_hover_shows_while_the_pointer_or_focus_is_in_it(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        Overlay::new("photo", Text::new("Sunset over the bay"))
            .show_on(OverlayShowOn::Hover)
            .child(div().size(px(200.0)).child(Button::new("play", "Play")))
            .into_any_element()
    });
    assert_eq!(scrims(cx), 0, "hidden at first");
    hover(cx, 100.0, 150.0);
    wait(cx, 300);
    assert_eq!(scrims(cx), 1, "the pointer is over it");
    hover(cx, 290.0, 290.0);
    wait(cx, 300);
    assert_eq!(scrims(cx), 0, "the pointer left");
    activate(cx);
    press(cx, "tab");
    wait(cx, 300);
    assert_eq!(scrims(cx), 1, "focus is inside it");
}

#[gpui::test]
fn an_overlay_s_open_overrides_when_it_shows(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let open = open.clone();
        move || {
            Overlay::new("photo", "Caption")
                .open(open.get())
                .child(div().size(px(200.0)))
                .into_any_element()
        }
    });
    assert_eq!(scrims(cx), 0, "closed, though it shows always");
    open.set(true);
    cx.update(|window, _| window.refresh());
    wait(cx, 300);
    assert_eq!(scrims(cx), 1, "opened");
}
#[gpui::test]
fn a_nav_icon_stays_round_in_every_theme(cx: &mut TestAppContext) {
    let cx = mount(cx, || NavIcon::new("✦").into_any_element());
    // The accent circle: the only quad not at the page's full size.
    let circle = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            let accent = cx.tokens().color.accent.hsla();
            let side = cx.tokens().size.element_md;
            window
                .rendered_scene()
                .quads
                .iter()
                .filter(|q| q.background == accent.into())
                .map(|q| {
                    (
                        q.bounds.size.width.0 / scale,
                        q.corner_radii.top_left.0 / scale,
                    )
                })
                .reduce(|a, b| (a.0, a.1.max(b.1)))
                .map(|(width, radius)| (width == side, radius == side / 2.0))
                .expect("an accent circle")
        })
    };
    assert_eq!(circle(cx), (true, true));
    // y2k's full radius is 0, but Astryx rounds the icon with 50%.
    cx.update(|_, cx| Theme::set_theme(&themes::Y2K, cx));
    assert_eq!(circle(cx), (true, true));
}
/// The status dot's quad: the one bordered in the surface color.
fn status_dot(cx: &mut VisualTestContext) -> gpui::Quad {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let surface = cx.tokens().color.background_surface.hsla();
        *window
            .rendered_scene()
            .quads
            .iter()
            .find(|q| q.border_color == surface && q.border_widths != Default::default())
            .expect("a status dot")
    })
}

#[gpui::test]
fn the_status_dot_follows_the_avatar_size_and_theme(cx: &mut TestAppContext) {
    let size = Rc::new(Cell::new(AvatarSize::Md));
    let cx = mount(cx, {
        let size = size.clone();
        move || {
            Avatar::new("jane")
                .name("Jane Doe")
                .size(size.get())
                .status(AvatarStatusDot::new().variant(AvatarStatusDotVariant::Error))
                .into_any_element()
        }
    });
    let scale = cx.update(|window, _| window.scale_factor());
    let side = |q: gpui::Quad| q.bounds.size.width.0 / scale;

    let dot = status_dot(cx);
    assert_eq!((side(dot), dot.border_widths.top.0 / scale), (10.0, 1.0));
    size.set(AvatarSize::Xl);
    let dot = status_dot(cx);
    assert_eq!((side(dot), dot.border_widths.top.0 / scale), (32.0, 4.0));
    assert_eq!(dot.corner_radii.top_left.0 / scale, 16.0, "round");

    // y2k's full radius is 0: its dots, like its circles, are square.
    let rounded = cx.update(|window, cx| {
        Theme::set_theme(&themes::Y2K, cx);
        window.draw(cx).clear(cx);
        window
            .rendered_scene()
            .quads
            .iter()
            .any(|q| q.corner_radii.top_left.0 > 0.0)
    });
    assert!(!rounded);
}
#[gpui::test]
fn banner_reports_toggle_and_dismiss(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let dismissed = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let (open, dismissed) = (open.clone(), dismissed.clone());
        move || {
            let (on_open, on_dismiss) = (open.clone(), dismissed.clone());
            Banner::new("banner", BannerStatus::Error, "Failed")
                .dismissable(true)
                .open(open.get())
                .on_open_change(move |next, _, _| on_open.set(*next))
                .on_dismiss(move |_, _, _| on_dismiss.set(on_dismiss.get() + 1))
                .child(Text::new("Details"))
                .into_any_element()
        }
    });

    // The toggle comes before the dismiss button.
    press(cx, "tab");
    press(cx, "enter");
    assert!(open.get());
    press(cx, "enter");
    assert!(!open.get());

    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(dismissed.get(), 1);
    assert!(!open.get());
}

#[gpui::test]
fn banner_opens_its_content_itself_unless_controlled(cx: &mut TestAppContext) {
    let reports = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let reports = reports.clone();
        move || {
            let reports = reports.clone();
            Banner::new("banner", BannerStatus::Info, "Notes")
                .on_open_change(move |next, _, _| reports.borrow_mut().push(*next))
                .child(Text::new("Details"))
                .into_any_element()
        }
    });
    let card = cx.update(|_, cx| cx.tokens().color.background_card.hsla());
    let expanded = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| window.find_by_label(label).expanded())
    };
    assert!(!paints(cx, card), "it starts closed");
    assert_eq!(expanded(cx, "Expand"), Some(false));
    press(cx, "tab");
    press(cx, "enter");
    assert!(paints(cx, card), "the toggle opens it");
    assert_eq!(expanded(cx, "Collapse"), Some(true));
    press(cx, "enter");
    assert!(!paints(cx, card));
    assert_eq!(*reports.borrow(), [true, false]);
}

#[gpui::test]
fn a_dismissed_banner_hides_and_hands_focus_back(cx: &mut TestAppContext) {
    let before = Rc::new(Cell::new(0));
    let dismissed = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let (before, dismissed) = (before.clone(), dismissed.clone());
        move || {
            let (before, dismissed) = (before.clone(), dismissed.clone());
            div()
                .flex()
                .flex_col()
                .child(
                    Button::new("before", "Before")
                        .on_click(move |_, _, _| before.set(before.get() + 1)),
                )
                .child(
                    Banner::new("banner", BannerStatus::Error, "Failed")
                        .dismissable(true)
                        .on_dismiss(move |_, _, _| dismissed.set(dismissed.get() + 1)),
                )
                .into_any_element()
        }
    });
    activate(cx);
    let fill = cx.update(|_, cx| cx.tokens().color.error_muted.hsla());
    assert!(paints(cx, fill));

    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(dismissed.get(), 1);
    assert!(!paints(cx, fill), "it hides itself");
    press(cx, "enter");
    assert_eq!(before.get(), 1, "focus is back on the button it came from");
}

#[gpui::test]
fn banner_controls_show_their_tooltips_on_focus(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        Banner::new("banner", BannerStatus::Error, "Failed")
            .dismissable(true)
            .child(Text::new("Details"))
            .into_any_element()
    });
    activate(cx);
    let fast_max = cx.update(|_, cx| cx.tokens().motion.duration.fast_max.as_millis() as u64);
    let settle = |cx: &mut VisualTestContext| {
        wait(cx, fast_max);
        tooltip_surface(cx)
    };
    assert!(settle(cx).is_none());

    press(cx, "tab");
    assert!(settle(cx).is_some(), "the toggle's tooltip shows");
    press(cx, "escape");
    assert!(settle(cx).is_none());
    press(cx, "tab");
    assert!(settle(cx).is_some(), "the dismiss button's tooltip shows");
}

#[cfg(not(target_os = "macos"))]
#[gpui::test]
fn built_in_text_follows_the_apps_translator(cx: &mut TestAppContext) {
    let cx = mount(cx, || Kbd::new("ctrl").into_any_element());
    let cap_width = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let neutral = gpui::Background::from(cx.tokens().color.neutral.hsla());
            window
                .rendered_scene()
                .quads
                .iter()
                .find(|q| q.background == neutral)
                .map(|q| q.bounds.size.width.0 / window.scale_factor())
                .expect("a key cap")
        })
    };
    let ctrl = cap_width(cx);
    cx.update(|_, cx| {
        gpui_asterism::i18n::set_translator(cx, |message, _| {
            (message.key == "@astryx.kbd.key.controlShort").then(|| "Steuerung".into())
        });
    });
    let steuerung = cap_width(cx);
    assert!(steuerung > ctrl + 20.0, "{ctrl} to {steuerung}");
}

#[cfg(not(target_os = "macos"))]
#[gpui::test]
fn built_in_text_follows_the_locale(cx: &mut TestAppContext) {
    let cx = mount(cx, || Kbd::new("ctrl").into_any_element());
    let cap_width = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let neutral = gpui::Background::from(cx.tokens().color.neutral.hsla());
            window
                .rendered_scene()
                .quads
                .iter()
                .find(|q| q.background == neutral)
                .map(|q| q.bounds.size.width.0 / window.scale_factor())
                .expect("a key cap")
        })
    };
    cx.update(|_, cx| {
        gpui_asterism::i18n::set_translator(cx, |message, _| {
            (message.key == "@astryx.kbd.key.controlShort" && message.locale == "de-DE")
                .then(|| "Steuerung".into())
        });
    });
    let ctrl = cap_width(cx);
    // Setting the locale redraws, and the translator sees it.
    cx.update(|_, cx| gpui_asterism::i18n::set_locale(cx, "de-DE"));
    let steuerung = cap_width(cx);
    assert!(steuerung > ctrl + 20.0, "{ctrl} to {steuerung}");
}
#[gpui::test]
fn switch_reports_the_next_value(cx: &mut TestAppContext) {
    let checked = Rc::new(Cell::new(false));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let (checked, changes) = (checked.clone(), changes.clone());
        move || {
            let (store, changes) = (checked.clone(), changes.clone());
            Switch::new("wifi", "Wi-Fi")
                .checked(checked.get())
                .on_change(move |value, _, _| {
                    store.set(*value);
                    changes.set(changes.get() + 1);
                })
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    assert!(checked.get());
    // The switch is controlled: the next render passes the stored value back.
    press(cx, "space");
    assert!(!checked.get());
    assert_eq!(changes.get(), 2);
}

#[gpui::test]
fn a_switch_slides_its_thumb_and_respects_reduced_motion(cx: &mut TestAppContext) {
    let (checked, changes) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
    let cx = mount(cx, switch(&checked, &changes, |switch| switch));
    // Away from the row, whose hover tints the track.
    hover(cx, 290.0, 290.0);
    // The thumb's left edge and width: the one round quad of the surface
    // color, 16px off and 20px on.
    let thumb = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let surface = gpui::Background::from(cx.tokens().color.background_surface.hsla());
            let scale = window.scale_factor();
            window
                .rendered_scene()
                .quads
                .iter()
                .find(|q| q.background == surface && q.bounds.size.width.0 < 21.0 * scale)
                .map(|q| (q.bounds.origin.x.0 / scale, q.bounds.size.width.0 / scale))
                .expect("the thumb")
        })
    };
    let track = |cx: &mut VisualTestContext, on: bool| {
        let color = cx.update(|_, cx| {
            let c = cx.tokens().color;
            if on { c.accent } else { c.background_gray }.hsla()
        });
        paints(cx, color)
    };
    assert_eq!(thumb(cx), (4.0, 16.0));
    assert!(track(cx, false));

    checked.set(true);
    cx.update(|window, _| window.refresh());
    thumb(cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(40));
    let (x, width) = thumb(cx);
    assert!(x > 4.0 && x < 18.0, "between its two ends: {x}");
    assert!(width > 16.0 && width < 20.0, "growing: {width}");
    assert!(!track(cx, false) && !track(cx, true), "its color fades");
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    assert_eq!(thumb(cx), (18.0, 20.0));
    assert!(track(cx, true));

    cx.update(|_, cx| cx.set_reduce_motion(true));
    checked.set(false);
    cx.update(|window, _| window.refresh());
    assert_eq!(thumb(cx), (4.0, 16.0), "at once under reduced motion");
}

#[gpui::test]
fn disabled_switch_does_not_change(cx: &mut TestAppContext) {
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let changes = changes.clone();
        move || {
            let changes = changes.clone();
            Switch::new("wifi", "Wi-Fi")
                .disabled(true)
                .on_change(move |_, _, _| changes.set(changes.get() + 1))
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    assert_eq!(changes.get(), 0);
}

/// A switch whose value lives in `checked`, counting its reports in
/// `changes`; `configure` adds the options under test.
fn switch(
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

#[gpui::test]
fn the_label_and_description_toggle_a_switch_but_its_info_button_does_not(cx: &mut TestAppContext) {
    let (checked, changes) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
    let cx = mount(
        cx,
        switch(&checked, &changes, |switch| {
            switch
                .description("Join known networks nearby")
                .label_tooltip("Turns off in flight mode")
        }),
    );
    // The label "A" starts after the 40px track and its 8px gap, on the
    // first line of the label column; the description is under it.
    click(cx, 52.0, 10.0);
    assert!(checked.get(), "a press on the label toggles");
    click(cx, 80.0, 30.0);
    assert!(!checked.get(), "a press on the description toggles");
    assert_eq!(changes.get(), 2);
    // The info button follows the label, 4px after it.
    click(cx, 70.0, 10.0);
    assert_eq!(
        changes.get(),
        2,
        "a press on the info button does not toggle"
    );
    assert!(settled_tooltip(cx).is_some(), "it pins its help instead");
}

#[gpui::test]
fn a_loading_switch_keeps_focus_but_does_not_toggle(cx: &mut TestAppContext) {
    let (checked, changes) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
    let cx = mount(
        cx,
        switch(&checked, &changes, |switch| switch.loading(true)),
    );
    click(cx, 10.0, 12.0);
    click(cx, 52.0, 12.0);
    let focused = cx.update(|window, cx| window.focused(cx).is_some());
    assert!(focused, "the track still takes focus");
    press(cx, "space");
    assert_eq!(changes.get(), 0);
}

#[gpui::test]
fn a_spread_switch_ignores_presses_between_its_label_and_track(cx: &mut TestAppContext) {
    let (checked, changes) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
    let cx = mount(
        cx,
        switch(&checked, &changes, |switch| {
            switch
                .label_position(SwitchLabelPosition::Start)
                .label_spacing(SwitchLabelSpacing::Spread)
                .width(px(300.0))
        }),
    );
    click(cx, 150.0, 12.0);
    assert_eq!(changes.get(), 0, "the space between them is no target");
    // The label comes first; the track sits at the field's far end.
    click(cx, 280.0, 12.0);
    assert!(checked.get());
    click(cx, 4.0, 12.0);
    assert!(!checked.get());
}

#[gpui::test]
fn a_disabled_switch_shows_its_message_on_hover(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        Switch::new("alerts", "Alerts")
            .disabled(true)
            .disabled_message("Turned off for your organization")
            .into_any_element()
    });
    hover(cx, 60.0, 12.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the message shows on hover");
}

#[gpui::test]
fn an_enabled_switch_shows_no_disabled_message(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        Switch::new("alerts", "Alerts")
            .disabled_message("Turned off for your organization")
            .into_any_element()
    });
    hover(cx, 60.0, 12.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_none());
}

#[gpui::test]
fn a_switch_reports_focus_and_blur(cx: &mut TestAppContext) {
    let events = Rc::new(RefCell::new(Vec::<&str>::new()));
    let cx = mount(cx, {
        let events = events.clone();
        move || {
            let (focus, blur) = (events.clone(), events.clone());
            Switch::new("wifi", "Wi-Fi")
                .on_focus(move |_, _, _| focus.borrow_mut().push("focus"))
                .on_blur(move |_, _, _| blur.borrow_mut().push("blur"))
                .into_any_element()
        }
    });
    activate(cx);
    click(cx, 10.0, 12.0);
    cx.update(|window, cx| {
        window.blur(cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(*events.borrow(), ["focus", "blur"]);
}
#[gpui::test]
fn checkbox_reports_the_next_value(cx: &mut TestAppContext) {
    let checked = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let checked = checked.clone();
        move || {
            let store = checked.clone();
            Checkbox::new("terms", "Accept")
                .checked(checked.get())
                .on_change(move |value, _, _| store.set(*value))
                .into_any_element()
        }
    });

    click(cx, 8.0, 8.0);
    assert!(checked.get());
    press(cx, "space");
    assert!(!checked.get());
}

#[gpui::test]
fn indeterminate_checkbox_reports_checked(cx: &mut TestAppContext) {
    let reported = Rc::new(Cell::new(None));
    let cx = mount(cx, {
        let reported = reported.clone();
        move || {
            let store = reported.clone();
            Checkbox::new("all", "Select all")
                .indeterminate(true)
                .on_change(move |value, _, _| store.set(Some(*value)))
                .into_any_element()
        }
    });

    click(cx, 8.0, 8.0);
    assert_eq!(reported.get(), Some(true));
}

/// A checkbox whose value lives in `checked`, counting its reports in
/// `changes`; `configure` adds the options under test.
fn checkbox(
    checked: &Rc<Cell<bool>>,
    changes: &Rc<Cell<usize>>,
    configure: impl Fn(Checkbox) -> Checkbox + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (checked, changes) = (checked.clone(), changes.clone());
    move || {
        let (store, changes) = (checked.clone(), changes.clone());
        configure(
            Checkbox::new("terms", "A")
                .checked(checked.get())
                .on_change(move |value, _, _| {
                    store.set(*value);
                    changes.set(changes.get() + 1);
                }),
        )
        .into_any_element()
    }
}

#[gpui::test]
fn a_checkbox_description_toggles_it_but_the_space_past_it_does_not(cx: &mut TestAppContext) {
    let (checked, changes) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
    let cx = mount(
        cx,
        checkbox(&checked, &changes, |checkbox| {
            checkbox.description("Read them first").width(px(400.0))
        }),
    );
    // The label column starts after the 24px box and its 8px gap; the
    // description is its second line.
    click(cx, 60.0, 30.0);
    assert!(checked.get(), "a press on the description toggles");
    click(cx, 360.0, 20.0);
    assert_eq!(changes.get(), 1, "the field's empty end is no target");
}

#[gpui::test]
fn loading_and_read_only_checkboxes_keep_focus_but_do_not_toggle(cx: &mut TestAppContext) {
    for configure in [
        (|checkbox: Checkbox| checkbox.loading(true)) as fn(Checkbox) -> Checkbox,
        |checkbox| checkbox.read_only(true),
    ] {
        let (checked, changes) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
        let view = mount(cx, checkbox(&checked, &changes, configure));
        click(view, 8.0, 12.0);
        let focused = view.update(|window, cx| window.focused(cx).is_some());
        assert!(focused, "the box still takes focus");
        press(view, "space");
        assert_eq!(changes.get(), 0);
    }
}

#[gpui::test]
fn a_disabled_checkbox_shows_its_message_on_hover(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        Checkbox::new("alerts", "Alerts")
            .disabled(true)
            .disabled_message("Turned off for your organization")
            .into_any_element()
    });
    hover(cx, 40.0, 12.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the message shows on hover");
}

#[gpui::test]
fn a_checkbox_reports_focus_and_blur(cx: &mut TestAppContext) {
    let events = Rc::new(RefCell::new(Vec::<&str>::new()));
    let cx = mount(cx, {
        let events = events.clone();
        move || {
            let (focus, blur) = (events.clone(), events.clone());
            Checkbox::new("terms", "Accept")
                .on_focus(move |_, _, _| focus.borrow_mut().push("focus"))
                .on_blur(move |_, _, _| blur.borrow_mut().push("blur"))
                .into_any_element()
        }
    });
    activate(cx);
    click(cx, 8.0, 12.0);
    cx.update(|window, cx| {
        window.blur(cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(*events.borrow(), ["focus", "blur"]);
}

#[gpui::test]
fn a_disabled_selector_shows_its_message_on_hover(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        Selector::new("fruit", "Fruit")
            .label_hidden(true)
            .disabled(true)
            .disabled_message("Ask an editor to change this")
            .option("Apple")
            .width(px(220.0))
            .into_any_element()
    });
    hover(cx, 60.0, 16.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the message shows on hover");
}

#[gpui::test]
fn a_disabled_selector_shows_its_message_on_keyboard_focus(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        Selector::new("fruit", "Fruit")
            .label_hidden(true)
            .disabled(true)
            .disabled_message("Ask an editor to change this")
            .option("Apple")
            .width(px(220.0))
            .into_any_element()
    });
    activate(cx);
    press(cx, "tab");
    wait(cx, 250);
    let focused = cx.update(|window, cx| window.focused(cx).is_some());
    assert!(focused, "the trigger keeps its Tab stop");
    assert!(tooltip_surface(cx).is_some(), "the message shows on focus");
}

#[gpui::test]
fn a_disabled_radio_list_shows_its_message_on_hover(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        RadioList::new("contact", "Contact")
            .label_hidden(true)
            .disabled(true)
            .disabled_message("Set by your organization")
            .item(RadioListItem::new("email", "Email"))
            .into_any_element()
    });
    hover(cx, 40.0, 12.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the message shows on hover");
}

#[gpui::test]
fn radio_list_reports_the_picked_value(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("email")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let (value, changes) = (value.clone(), changes.clone());
        move || {
            let (store, changes) = (value.clone(), changes.clone());
            RadioList::new("contact", "Contact")
                .label_hidden(true)
                .value(value.borrow().clone())
                .item(RadioListItem::new("email", "Email"))
                .item(RadioListItem::new("sms", "SMS"))
                .item(RadioListItem::new("push", "Push").disabled(true))
                .on_change(move |picked, _, _| {
                    *store.borrow_mut() = picked.clone();
                    changes.set(changes.get() + 1);
                })
                .into_any_element()
        }
    });

    // Rows are 24px tall with an 8px gap.
    click(cx, 8.0, 44.0);
    assert_eq!(&*value.borrow(), "sms");
    // Picking the selected option, or a disabled one, reports nothing.
    click(cx, 8.0, 44.0);
    click(cx, 8.0, 76.0);
    assert_eq!(changes.get(), 1);

    // The group is one tab stop, entered on the checked radio; the arrow
    // keys move and pick, skipping the disabled option and wrapping.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "space");
    assert_eq!(
        changes.get(),
        1,
        "Space on the checked radio reports nothing"
    );
    press(cx, "down");
    assert_eq!(&*value.borrow(), "email");
    press(cx, "up");
    assert_eq!(&*value.borrow(), "sms");
    assert_eq!(changes.get(), 3);
}

/// A fill-layout segmented control across the 300px harness: Day, Week,
/// Month (disabled), each about 97px wide, whose value lives in `value`.
fn segmented(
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

#[gpui::test]
fn segmented_control_reports_the_picked_value(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, segmented(&value, &changes, false));

    click(cx, 50.0, 16.0);
    assert_eq!(&*value.borrow(), "day");
    // Picking the selected segment, or a disabled one, reports nothing.
    click(cx, 50.0, 16.0);
    click(cx, 250.0, 16.0);
    assert_eq!(changes.get(), 1);

    // The group is one tab stop, entered on the selected segment; the arrow
    // keys move and pick, skipping the disabled segment and wrapping.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "right");
    assert_eq!(&*value.borrow(), "week");
    press(cx, "right");
    assert_eq!(&*value.borrow(), "day");
    press(cx, "left");
    assert_eq!(&*value.borrow(), "week");
    assert_eq!(changes.get(), 4);
}

#[gpui::test]
fn home_and_end_pick_a_segment_and_vertical_arrows_do_not(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let passed = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let (control, passed) = (segmented(&value, &changes, false), passed.clone());
        move || {
            let passed = passed.clone();
            div()
                .on_key_down(move |_, _, _| passed.set(passed.get() + 1))
                .child(control())
                .into_any_element()
        }
    });
    cx.update(|window, cx| window.focus_next(cx));
    press(cx, "down");
    press(cx, "up");
    assert_eq!((changes.get(), passed.get()), (0, 2), "left to the parents");
    press(cx, "home");
    assert_eq!(&*value.borrow(), "day");
    press(cx, "home");
    assert_eq!(changes.get(), 1);
    press(cx, "end");
    assert_eq!(&*value.borrow(), "week", "the last one is disabled");
    press(cx, "right");
    assert_eq!(&*value.borrow(), "day", "focus moved along");
    assert_eq!(passed.get(), 2);
}

#[gpui::test]
fn a_press_picks_the_segment_it_ends_on(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, segmented(&value, &changes, false));
    let mut slide = |from: f32, to: (f32, f32)| {
        let (from, to) = (point(px(from), px(16.0)), point(px(to.0), px(to.1)));
        cx.simulate_mouse_move(from, None, Modifiers::default());
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        (value.borrow().to_string(), changes.get())
    };
    assert_eq!(slide(150.0, (50.0, 16.0)), ("day".into(), 1));
    assert_eq!(slide(50.0, (250.0, 16.0)), ("day".into(), 1), "disabled");
    assert_eq!(slide(150.0, (150.0, 200.0)), ("day".into(), 1), "outside");
    assert_eq!(slide(250.0, (150.0, 16.0)), ("week".into(), 2));
    assert_eq!(slide(50.0, (50.0, 16.0)), ("day".into(), 3), "a click");
}

#[gpui::test]
fn disabled_segmented_control_does_not_change(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, segmented(&value, &changes, true));

    click(cx, 50.0, 16.0);
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "space");
    assert_eq!(changes.get(), 0);
    assert_eq!(&*value.borrow(), "week");
}

#[gpui::test]
fn segmented_selection_slides_and_respects_reduced_motion(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, segmented(&value, &changes, false));
    // The left edges of the selected surface: quads in the surface color as
    // tall as a segment. The scene splits a rounded quad into clipped tiles
    // that share its bounds.
    let surface_x = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let t = cx.tokens();
            let surface = gpui::Background::from(t.color.background_surface.hsla());
            let height = (t.size.element_md - 4.0) * window.scale_factor();
            window
                .rendered_scene()
                .quads
                .iter()
                .filter(|q| {
                    q.background == surface && (q.bounds.size.height.0 - height).abs() < 0.5
                })
                .map(|q| q.bounds.origin.x.0 / window.scale_factor())
                .fold(Vec::<f32>::new(), |mut xs, x| {
                    if !xs.contains(&x) {
                        xs.push(x);
                    }
                    xs
                })
        })
    };
    let at_rest = surface_x(cx);
    assert_eq!(at_rest.len(), 1, "{at_rest:?}");
    let week = at_rest[0];

    click(cx, 50.0, 16.0);
    let start = surface_x(cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(40));
    let moving = surface_x(cx);
    assert_eq!(moving.len(), 1, "one lens while sliding: {moving:?}");
    assert!(
        moving[0] < start[0] + 0.01 && moving[0] < week && moving[0] > 2.5,
        "the lens should be between Week and Day: {start:?} {moving:?}"
    );
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    let day = surface_x(cx);
    assert!((day[0] - 2.0).abs() < 0.01, "at rest on Day: {day:?}");

    cx.update(|_, cx| cx.set_reduce_motion(true));
    click(cx, 150.0, 16.0);
    let jumped = surface_x(cx);
    assert!((jumped[0] - week).abs() < 0.01, "moved at once: {jumped:?}");
}

/// A tab list whose value lives in `value`: Home, Activity, and Team
/// (disabled). Reports every pick to `picks`.
fn tab_list(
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

/// A tab list whose value lives in `value`: Home, then a "More" menu with
/// Settings and Billing. Reports every pick to `picks`.
fn tab_menu_list(
    value: &Rc<RefCell<SharedString>>,
    picks: &Rc<RefCell<Vec<SharedString>>>,
) -> impl Fn() -> AnyElement + 'static {
    let (value, picks) = (value.clone(), picks.clone());
    move || {
        let (store, picks) = (value.clone(), picks.clone());
        TabList::new("sections")
            .value(value.borrow().clone())
            .tab(Tab::new("home", "Home"))
            .menu(
                TabMenu::new("More")
                    .option(TabMenuOption::new("settings", "Settings"))
                    .option(TabMenuOption::new("billing", "Billing")),
            )
            .on_change(move |picked, _, _| {
                *store.borrow_mut() = picked.clone();
                picks.borrow_mut().push(picked.clone());
            })
            .into_any_element()
    }
}

/// Whether a surface in the popover background taller than a line of text
/// shows, once any entrance has run: an open menu's, not the keyboard
/// hint's.
fn menu_surface_shown(cx: &mut VisualTestContext) -> bool {
    wait(cx, 500);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let background = cx.tokens().color.background_popover.hsla();
        let tall = gpui::ScaledPixels(64.0 * window.scale_factor());
        window
            .rendered_scene()
            .quads
            .iter()
            .any(|q| q.background == background.into() && q.bounds.size.height > tall)
    })
}

#[gpui::test]
fn a_tab_menu_picks_its_options_and_gives_focus_back(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("home")));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, tab_menu_list(&value, &picks));
    assert!(!menu_surface_shown(cx));

    // A click opens it with focus on the first option, which Enter picks.
    click(cx, 100.0, 16.0);
    settle(cx);
    assert!(menu_surface_shown(cx), "a click opens the menu");
    press_settled(cx, "enter");
    assert_eq!(*picks.borrow(), ["settings"]);
    assert!(!menu_surface_shown(cx), "picking closes it");

    // Holding the selection, the trigger is the list's stop; Enter opens it.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press_settled(cx, "enter");
    assert!(menu_surface_shown(cx));
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(&*value.borrow(), "billing");
    // Focus came back to the trigger: Enter opens it again, Escape closes.
    press_settled(cx, "enter");
    assert!(menu_surface_shown(cx), "focus went back to the trigger");
    press_settled(cx, "escape");
    assert!(!menu_surface_shown(cx));
    // Tab closes it too.
    press_settled(cx, "enter");
    press_settled(cx, "tab");
    assert!(!menu_surface_shown(cx));
    // Still on the trigger, Left reaches Home.
    press_settled(cx, "left");
    press_settled(cx, "enter");
    assert_eq!(*picks.borrow(), ["settings", "billing", "home"]);

    // A press outside closes it; a click on the trigger toggles it.
    click(cx, 100.0, 16.0);
    settle(cx);
    assert!(menu_surface_shown(cx));
    click(cx, 600.0, 500.0);
    assert!(!menu_surface_shown(cx), "a press outside closes it");
    click(cx, 100.0, 16.0);
    settle(cx);
    click(cx, 100.0, 16.0);
    assert!(!menu_surface_shown(cx), "the trigger toggles it closed");
}

#[gpui::test]
fn a_press_in_a_tab_menu_picks_the_option_it_ends_on(cx: &mut TestAppContext) {
    let left = MouseButton::Left;
    let value = Rc::new(RefCell::new(SharedString::from("home")));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, tab_menu_list(&value, &picks));
    activate(cx);
    let open = |cx: &mut VisualTestContext| {
        click(cx, 100.0, 16.0);
        settle(cx);
        assert!(menu_surface_shown(cx));
        let (x, y) = center_of(cx, "Settings");
        point(px(x), px(y))
    };

    let settings = open(cx);
    hold(cx, settings, left);
    let billing = slide_to(cx, "Billing", left);
    let_go(cx, billing, left);
    assert_eq!(*picks.borrow(), ["billing"]);
    assert!(!menu_surface_shown(cx));

    // The option slid over has focus. Let go on the heading, nothing happens.
    let settings = open(cx);
    hold(cx, settings, left);
    cx.simulate_mouse_move(billing, Some(left), Modifiers::default());
    settle(cx);
    assert_eq!(focused_node(cx).as_deref(), Some("Billing"));
    let_go(cx, settings - point(px(0.0), px(28.0)), left);
    assert!(menu_surface_shown(cx), "let go on the heading");
    assert_eq!(picks.borrow().len(), 1);

    // Outside, it closes; a click picks once.
    hold(cx, settings, left);
    let_go(cx, point(px(600.0), px(500.0)), left);
    assert!(!menu_surface_shown(cx), "let go outside");
    let settings = open(cx);
    click(cx, settings.x.into(), settings.y.into());
    assert_eq!(*picks.borrow(), ["billing", "settings"]);
}

#[gpui::test]
fn menus_and_popovers_tell_what_they_open_and_what_is_checked(cx: &mut TestAppContext) {
    use gpui::accesskit::HasPopup;
    let open = Rc::new(Cell::new(false));
    let shown = open.clone();
    let cx = mount(cx, move || {
        let open = shown.get();
        div()
            .flex()
            .child(
                DropdownMenu::new("view")
                    .button(Button::new("view-button", "View"))
                    .open(open)
                    .child(DropdownMenuCheckboxItem::new("Wrap").checked(true))
                    .child(DropdownMenuCheckboxItem::new("Grid"))
                    .child(DropdownMenuSubMenu::new("More")),
            )
            .child(Popover::new("filters", IconButton::new("f", "Filters", "f")).open(open))
            .child(DateInput::new("day", "Day"))
            .into_any_element()
    });
    let popups = |cx: &mut VisualTestContext| {
        let nodes = written_nodes(cx);
        let find = |label: &str| {
            let node = nodes.iter().find(|node| node.label() == Some(label));
            let node = node.unwrap_or_else(|| panic!("no {label}: {nodes:?}"));
            (node.has_popup(), node.is_expanded())
        };
        (find("View"), find("Filters"))
    };
    let dialog = Some(HasPopup::Dialog);
    let menu = Some(HasPopup::Menu);
    assert_eq!(popups(cx), ((menu, Some(false)), (dialog, Some(false))));
    open.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(popups(cx), ((menu, Some(true)), (dialog, Some(true))));
    assert_eq!(written_node(cx, "More").has_popup(), menu);
    let rows = nodes_with_role(cx, "MenuItemCheckBox");
    let checked: Vec<_> = rows.iter().map(|node| node["toggled"].as_str()).collect();
    assert_eq!(checked, [Some("True"), Some("False")]);
    // A date field says whether its calendar shows, as a combo box.
    let day = nodes_with_role(cx, "ComboBox");
    assert_eq!(day.len(), 1);
    assert_eq!(day[0]["expanded"], false);
}
/// The quads with a border in the focus outline color: the focus ring's.
fn focus_ring_quads(cx: &mut VisualTestContext) -> Vec<gpui::Bounds<gpui::ScaledPixels>> {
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

#[gpui::test]
fn tab_list_picks_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("activity")));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, tab_list(&value, &picks));

    click(cx, 20.0, 16.0);
    assert_eq!(&*value.borrow(), "home");
    // The disabled tab, at the right, reports nothing.
    click(cx, 180.0, 16.0);
    assert_eq!(*picks.borrow(), ["home"]);
    assert!(focus_ring_quads(cx).is_empty(), "no ring after a click");

    // The list is one tab stop, on the selected tab; the arrows move focus
    // and skip the disabled tab, and Space picks the focused tab.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "right");
    assert!(
        !focus_ring_quads(cx).is_empty(),
        "the focused tab shows its ring"
    );
    press(cx, "space");
    assert_eq!(&*value.borrow(), "activity");
    press(cx, "right");
    press(cx, "enter");
    assert_eq!(
        &*value.borrow(),
        "home",
        "Right wraps past the disabled tab"
    );
    assert_eq!(*picks.borrow(), ["home", "activity", "home"]);
}

#[gpui::test]
fn tab_indicator_fades_to_the_picked_tab(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("home")));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, tab_list(&value, &picks));
    // The indicators: quads in the accent's hue, 2px tall, with their alpha.
    let indicators = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let accent = cx.tokens().color.accent.hsla();
            let height = 2.0 * window.scale_factor();
            let mut found: Vec<(f32, f32)> = window
                .rendered_scene()
                .quads
                .iter()
                .filter_map(|q| {
                    let c = q.background.as_solid()?;
                    ((q.bounds.size.height.0 - height).abs() < 0.01
                        && (c.h - accent.h).abs() < 0.01
                        && c.a > 0.0)
                        .then(|| (q.bounds.origin.x.0 / window.scale_factor(), c.a))
                })
                .collect();
            found.dedup_by(|a, b| a.0 == b.0);
            found
        })
    };
    let rest = indicators(cx);
    assert_eq!(rest.len(), 1, "{rest:?}");
    assert!((rest[0].1 - 1.0).abs() < 0.01);

    click(cx, 100.0, 16.0);
    assert_eq!(&*value.borrow(), "activity");
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(40));
    let fading = indicators(cx);
    assert_eq!(fading.len(), 2, "both underlines while fading: {fading:?}");
    assert!(fading.iter().all(|(_, a)| *a < 1.0), "{fading:?}");
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    let after = indicators(cx);
    assert_eq!(after.len(), 1, "{after:?}");
    assert!(after[0].0 > rest[0].0, "under Activity: {after:?}");
}

/// The 2px tall underlines in the primary icon color and their alpha.
fn menu_underlines(cx: &mut VisualTestContext) -> Vec<f32> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let icon = cx.tokens().color.icon_primary.hsla();
        let height = 2.0 * window.scale_factor();
        let mut found: Vec<f32> = window
            .rendered_scene()
            .quads
            .iter()
            .filter_map(|q| {
                let c = q.background.as_solid()?;
                let same = gpui::Hsla { a: icon.a, ..c } == icon;
                ((q.bounds.size.height.0 - height).abs() < 0.01 && same && c.a > 0.0)
                    .then_some(c.a / icon.a)
            })
            .collect();
        found.dedup();
        found
    })
}

#[gpui::test]
fn a_tab_menus_underline_fades_in_and_out(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("home")));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, tab_menu_list(&value, &picks));
    assert!(menu_underlines(cx).is_empty());
    // Under reduced motion the underline still fades.
    for reduce_motion in [false, true] {
        cx.update(|_, cx| cx.set_reduce_motion(reduce_motion));
        for (next, rest) in [("billing", &[1.0][..]), ("home", &[])] {
            *value.borrow_mut() = next.into();
            cx.update(|window, _| window.refresh());
            menu_underlines(cx);
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(40));
            let fading = menu_underlines(cx);
            assert!(
                fading.len() == 1 && fading[0] < 1.0,
                "to {next}: {fading:?}"
            );
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(400));
            assert_eq!(menu_underlines(cx), rest, "at rest on {next}");
        }
    }
}

#[gpui::test]
fn an_outset_tab_list_starts_on_its_cards_content_line(cx: &mut TestAppContext) {
    let edge = Rc::new(Cell::new((TabListEdge::Padded, false)));
    let cx = mount(cx, {
        let edge = edge.clone();
        move || {
            let (edge, in_toolbar) = edge.get();
            let list = TabList::new("sections")
                .value("overview")
                .edge(edge)
                .tab(Tab::new("overview", "Overview"));
            gpui_asterism::Card::new()
                .w(px(300.0))
                .padding(SpacingStep::S4)
                .map(|card| {
                    if in_toolbar {
                        // Not an item of the toolbar itself, which would
                        // align it.
                        card.child(
                            gpui_asterism::Toolbar::new("tools", "Tools").start(div().child(list)),
                        )
                    } else {
                        card.child(list)
                    }
                })
                .into_any_element()
        }
    });
    let mut label_x = |to| {
        edge.set(to);
        cx.update(|window, _| window.refresh());
        strip_at(cx).0.unwrap()
    };
    let padded = label_x((TabListEdge::Padded, false));
    for edge in [
        TabListEdge::Outset,
        TabListEdge::OutsetStart,
        TabListEdge::Bleed,
    ] {
        assert_eq!(label_x((edge, false)), padded - 12.0, "{edge:?}");
    }
    assert_eq!(label_x((TabListEdge::OutsetEnd, false)), padded);
    assert_eq!(
        label_x((TabListEdge::Outset, true)),
        label_x((TabListEdge::Padded, true)),
        "a toolbar aligns its own items"
    );
}

/// A 200px tab list of eight tabs that scrolls, with `value` selected.
fn scrolling_tab_list(value: &'static str) -> impl Fn() -> AnyElement + 'static {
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

/// Where the selected tab's underline starts, and the scroll arrows shown,
/// as the x of each: quads in the popover background, element-sized.
fn strip_at(cx: &mut VisualTestContext) -> (Option<f32>, Vec<f32>) {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let accent = cx.tokens().color.accent.hsla();
        let popover = cx.tokens().color.background_popover.hsla();
        let quads = &window.rendered_scene().quads;
        let underline = quads
            .iter()
            .find(|q| {
                q.background.as_solid().is_some_and(|c| c == accent)
                    && (q.bounds.size.height.0 - 2.0 * scale).abs() < 0.01
            })
            .map(|q| q.bounds.origin.x.0 / scale);
        let mut arrows: Vec<f32> = quads
            .iter()
            .filter(|q| {
                q.background.as_solid() == Some(popover)
                    && (q.bounds.size.width.0 - 32.0 * scale).abs() < 0.01
            })
            .map(|q| q.bounds.origin.x.0 / scale)
            .collect();
        arrows.dedup();
        (underline, arrows)
    })
}

#[gpui::test]
fn a_scrolling_tab_list_shows_the_selected_tab_and_scrolls_by_its_arrows(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, scrolling_tab_list("Notifications"));
    // The last tab is scrolled into view, past the end fade, so only the
    // start arrow shows.
    let (underline, arrows) = strip_at(cx);
    let revealed = underline.expect("the selected tab's underline");
    assert!(revealed > 32.0 && revealed < 200.0 - 32.0, "{revealed}");
    assert_eq!(arrows, [0.0], "only the start arrow");

    // An arrow press scrolls most of the strip's width (160px), smoothly.
    click(cx, 16.0, 16.0);
    wait(cx, 20);
    let (moving, _) = strip_at(cx);
    let moving = moving.expect("still in view early on");
    assert!(
        moving > revealed + 1.0 && moving < revealed + 100.0,
        "{moving}"
    );
    wait(cx, 500);
    let (paged, arrows) = strip_at(cx);
    assert_eq!(paged, None, "scrolled out of view");
    assert_eq!(arrows, [0.0, 168.0], "both edges overflow");

    // Under reduced motion it scrolls at once.
    cx.update(|_, cx| cx.set_reduce_motion(true));
    click(cx, 184.0, 16.0);
    let (back, _) = strip_at(cx);
    assert_eq!(back, Some(revealed));

    // A tab taking focus scrolls into view: Home reaches the first tab and
    // the strip back to its start.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "home");
    let (_, arrows) = strip_at(cx);
    assert_eq!(arrows, [168.0], "only the end arrow");
}

#[gpui::test]
fn a_tab_list_scrolls_a_newly_selected_tab_into_view(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new("Overview"));
    let cx = mount(cx, {
        let value = value.clone();
        move || scrolling_tab_list(*value.borrow())()
    });
    let (underline, arrows) = strip_at(cx);
    assert_eq!(underline, Some(12.0));
    assert_eq!(arrows, [168.0]);

    *value.borrow_mut() = "Security";
    cx.update(|window, _| window.refresh());
    // Once the underline has faded in under Security.
    wait(cx, 500);
    let (underline, _) = strip_at(cx);
    let shown = underline.unwrap();
    assert!(shown > 32.0 && shown < 200.0 - 32.0, "{shown}");
}

#[gpui::test]
fn a_visible_overflow_tab_list_does_not_scroll(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .w(px(200.0))
            .child(
                TabList::new("sections")
                    .overflow(TabListOverflow::Visible)
                    .value("security")
                    .tab(Tab::new("overview", "Overview"))
                    .tab(Tab::new("activity", "Activity"))
                    .tab(Tab::new("members", "Members"))
                    .tab(Tab::new("security", "Security")),
            )
            .into_any_element()
    });
    let (underline, arrows) = strip_at(cx);
    assert!(underline.unwrap() > 200.0, "spills out: {underline:?}");
    assert!(arrows.is_empty());
}
/// A text input whose value lives in `value`; `accept` decides whether an
/// edit is stored. Reports every edit to `reported`.
fn text_input(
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
const FIELD: (f32, f32) = (40.0, 44.0);

#[gpui::test]
fn text_input_reports_typed_text(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, text_input(&value, &reported, true, |input| input));

    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.simulate_input("a");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(&*value.borrow(), "Ada");
    press(cx, "backspace");
    assert_eq!(&*value.borrow(), "Ad");
    assert_eq!(*reported.borrow(), ["Ada", "Ad"]);
}

/// As in a browser, where the next letter replaces what was there; a text
/// area keeps its caret.
#[gpui::test]
fn tab_selects_the_text_of_the_field_it_enters(cx: &mut TestAppContext) {
    let values = Rc::new(RefCell::new([
        SharedString::from("Ada"),
        "Grace".into(),
        "Notes".into(),
    ]));
    let cx = mount_in_root(cx, {
        let values = values.clone();
        move || {
            let keep = |index: usize| {
                let values = values.clone();
                move |text: &SharedString, window: &mut Window, _: &mut gpui_asterism::App| {
                    values.borrow_mut()[index] = text.clone();
                    window.refresh();
                }
            };
            let [first, last, notes] = values.borrow().clone();
            gpui_asterism::VStack::new()
                .child(
                    TextInput::new("first", "First")
                        .value(first)
                        .on_change(keep(0)),
                )
                .child(
                    TextInput::new("last", "Last")
                        .value(last)
                        .on_change(keep(1)),
                )
                .child(
                    TextArea::new("notes", "Notes")
                        .value(notes)
                        .on_change(keep(2)),
                )
                .into_any_element()
        }
    });
    let value = |index: usize| values.borrow()[index].to_string();
    activate(cx);
    press_settled(cx, "tab");
    type_text(cx, "Eve");
    assert_eq!(value(0), "Eve");
    press_settled(cx, "tab");
    type_text(cx, "H");
    assert_eq!(value(1), "H");
    press_settled(cx, "tab");
    type_text(cx, "!");
    assert!(value(2).contains("Notes"), "{}", value(2));

    // Back with Shift+Tab, too; a click only places the caret.
    press_settled(cx, "shift-tab");
    type_text(cx, "Hopper");
    assert_eq!(value(1), "Hopper");
    let at = cx.update(|window, _| {
        let fields = window.find_all_by_role(Role::TextInput);
        fields[0].bounds().center()
    });
    click(cx, f32::from(at.x), f32::from(at.y));
    settle(cx);
    type_text(cx, "!");
    assert_eq!(value(0), "Eve!");
}

#[gpui::test]
fn text_input_is_controlled(cx: &mut TestAppContext) {
    // The owner keeps "Ad": each edit is reported, then undone on the next
    // render, so the second edit starts from "Ad" again.
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, text_input(&value, &reported, false, |input| input));

    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.simulate_input("a");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "end");
    cx.simulate_input("m");
    assert_eq!(*reported.borrow(), ["Ada", "Adm"]);

    // A new value from the owner replaces the text without a report.
    *value.borrow_mut() = "Grace".into();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "end");
    cx.simulate_input("s");
    assert_eq!(*reported.borrow(), ["Ada", "Adm", "Graces"]);
}

#[gpui::test]
fn disabled_and_read_only_text_inputs_do_not_change(cx: &mut TestAppContext) {
    for read_only in [false, true] {
        let value = Rc::new(RefCell::new(SharedString::from("Ada")));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let cx = mount(
            cx,
            text_input(&value, &reported, true, move |input| {
                input.disabled(!read_only).read_only(read_only)
            }),
        );

        click(cx, FIELD.0, FIELD.1);
        press(cx, "end");
        cx.simulate_input("x");
        press(cx, "backspace");
        assert_eq!(&*value.borrow(), "Ada", "read only: {read_only}");
        assert!(reported.borrow().is_empty(), "read only: {read_only}");
    }
}
#[gpui::test]
fn text_input_reports_enter_unless_disabled(cx: &mut TestAppContext) {
    for (disabled, read_only, expected) in [(false, false, 1), (false, true, 1), (true, false, 0)] {
        let enters = Rc::new(Cell::new(0));
        let cx = mount(cx, {
            let enters = enters.clone();
            move || {
                let enters = enters.clone();
                TextInput::new("name", "Name")
                    .value("Ada")
                    .disabled(disabled)
                    .read_only(read_only)
                    .on_enter(move |value, _, _| {
                        assert_eq!(value, "Ada");
                        enters.set(enters.get() + 1);
                    })
                    .into_any_element()
            }
        });

        click(cx, FIELD.0, FIELD.1);
        // A disabled field keeps its tab stop, so reach it by keyboard too.
        cx.update(|window, cx| {
            window.blur(cx);
            window.focus_next(cx);
        });
        press(cx, "enter");
        assert_eq!(
            enters.get(),
            expected,
            "disabled: {disabled}, read only: {read_only}"
        );
    }
}

#[gpui::test]
fn the_clear_button_empties_a_text_input_and_focuses_it(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ada")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        text_input(&value, &reported, true, |input| {
            input.width(px(320.0)).has_clear(true)
        }),
    );

    // The 20px button ends at the field's inline padding.
    click(cx, 297.0, FIELD.1);
    assert_eq!(*reported.borrow(), [""]);
    assert_eq!(&*value.borrow(), "");
    // The field took focus, so typing goes into it.
    cx.simulate_input("G");
    assert_eq!(&*value.borrow(), "G");
}

#[gpui::test]
fn a_press_on_a_clear_button_leaves_focus_where_it_is(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ada")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        text_input(&value, &reported, true, |input| {
            input.width(px(320.0)).has_clear(true)
        }),
    );
    let clear = point(px(297.0), px(FIELD.1));
    cx.simulate_mouse_move(clear, None, Modifiers::default());
    cx.simulate_mouse_down(clear, MouseButton::Left, Modifiers::default());
    assert!(cx.update(|window, cx| window.focused(cx).is_none()));
    cx.simulate_mouse_up(clear, MouseButton::Left, Modifiers::default());
    assert_eq!(*reported.borrow(), [""]);
}

#[gpui::test]
fn a_read_only_text_input_has_no_clear_button(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ada")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        text_input(&value, &reported, true, |input| {
            input.width(px(320.0)).has_clear(true).read_only(true)
        }),
    );
    click(cx, 297.0, FIELD.1);
    assert!(reported.borrow().is_empty());
}

#[gpui::test]
fn a_disabled_text_input_shows_its_message_on_hover(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        TextInput::new("name", "Name")
            .value("Ada")
            .disabled(true)
            .disabled_message("Only editors can rename")
            .into_any_element()
    });
    hover(cx, FIELD.0, FIELD.1);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the message shows on hover");
}

/// A number input whose value lives in `value`; every report goes to
/// `reported`.
fn number_input(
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

// The 16px stepper column ends at the field's right border; the increment
// fills its top half, the decrement its bottom half.
const INCREMENT: (f32, f32) = (231.0, 36.0);
const DECREMENT: (f32, f32) = (231.0, 52.0);

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn a_number_input_commits_its_draft_on_enter_and_blur(cx: &mut TestAppContext) {
    let entered = Rc::new(RefCell::new(Vec::new()));
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        number_input(&value, &reported, {
            let entered = entered.clone();
            move |input| {
                let entered = entered.clone();
                input
                    .max(100.0)
                    .on_enter(move |value, _, _| entered.borrow_mut().push(*value))
            }
        }),
    );
    activate(cx);

    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    press(cx, "backspace");
    cx.simulate_input("12");
    draw(cx);
    assert!(reported.borrow().is_empty(), "typing only drafts");
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [Some(12.0)]);
    assert_eq!(*entered.borrow(), [Some(12.0)], "the number it commits");
    press(cx, "enter");
    assert_eq!(*entered.borrow(), [Some(12.0); 2], "nothing to commit");

    // Past the range, a draft commits as the bound.
    cx.simulate_input("00");
    draw(cx);
    cx.update(|window, cx| {
        window.blur(cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(*reported.borrow(), [Some(12.0), Some(100.0)]);
}

#[gpui::test]
fn a_number_input_keeps_text_that_is_no_number_and_says_so(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let errors = Rc::new(RefCell::new(Vec::<Option<String>>::new()));
    let cx = mount(
        cx,
        number_input(&value, &reported, {
            let errors = errors.clone();
            move |input| {
                let errors = errors.clone();
                input.on_entry_error_change(move |error, _, _| {
                    errors
                        .borrow_mut()
                        .push(error.as_ref().map(|e| e.kind().to_owned()));
                })
            }
        }),
    );
    activate(cx);

    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.simulate_input("x");
    draw(cx);
    assert!(errors.borrow().is_empty(), "no rejection while typing");
    press(cx, "enter");
    assert_eq!(*errors.borrow(), [Some("unreadable".to_owned())]);
    assert!(reported.borrow().is_empty());

    // Valid again, the rejection ends; Enter commits.
    press(cx, "backspace");
    assert_eq!(*errors.borrow(), [Some("unreadable".to_owned()), None]);
    cx.simulate_input("1");
    draw(cx);
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [Some(51.0)]);
}

#[gpui::test]
fn a_removed_number_input_takes_its_error_back(cx: &mut TestAppContext) {
    let shown = Rc::new(Cell::new(true));
    let errors = Rc::new(RefCell::new(Vec::<bool>::new()));
    let cx = mount(cx, {
        let (shown, errors) = (shown.clone(), errors.clone());
        move || {
            let errors = errors.clone();
            div()
                .when(shown.get(), |this| {
                    this.child(
                        NumberInput::new("quantity", "Quantity")
                            .width(px(240.0))
                            .min(2.0)
                            .max(9.0)
                            .value(5.0)
                            .on_entry_error_change(move |error, _, _| {
                                errors.borrow_mut().push(error.is_some());
                            }),
                    )
                })
                .into_any_element()
        }
    });
    activate(cx);
    let field = &nodes_with_role(cx, "SpinButton")[0].to_string();
    assert!(field.contains("2.0") && field.contains("9.0"), "{field}");
    click(cx, FIELD.0, FIELD.1);
    cx.simulate_input("x");
    press(cx, "enter");
    assert_eq!(*errors.borrow(), [true]);
    shown.set(false);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(*errors.borrow(), [true, false]);
}

#[gpui::test]
fn number_input_keys_step_on_the_grid(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        number_input(&value, &reported, |input| input.min(0.0).max(8.0).step(2.0)),
    );
    activate(cx);

    click(cx, FIELD.0, FIELD.1);
    press(cx, "up");
    press(cx, "up");
    press(cx, "up");
    press(cx, "down");
    // 5 lands on 6 of the grid from 0, then 8, the bound, holds.
    assert_eq!(*reported.borrow(), [Some(6.0), Some(8.0), Some(6.0)]);
}

#[gpui::test]
fn disabled_and_read_only_number_inputs_do_not_step(cx: &mut TestAppContext) {
    for read_only in [false, true] {
        let value = Rc::new(Cell::new(Some(5.0)));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let cx = mount(
            cx,
            number_input(&value, &reported, move |input| {
                input
                    .disabled(!read_only)
                    .read_only(read_only)
                    .has_number_steppers(true)
            }),
        );
        activate(cx);
        click(cx, FIELD.0, FIELD.1);
        press(cx, "up");
        click(cx, INCREMENT.0, INCREMENT.1);
        assert!(reported.borrow().is_empty(), "read only: {read_only}");
    }
}

#[gpui::test]
fn a_plain_token_tells_its_hidden_label_and_its_description(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(Token::new("hidden", "Draft").label_hidden(true))
            .child(Token::new("described", "Shipped").description("Left the harbor"))
            .child(Token::new("plain", "New"))
            .into_any_element()
    });
    let said = |node: &serde_json::Value, key: &str| node[key].as_str().map(str::to_owned);
    let mut tokens: Vec<_> = nodes_with_role(cx, "Group")
        .iter()
        .map(|node| (said(node, "label"), said(node, "description")))
        .collect();
    tokens.sort();
    assert_eq!(
        tokens,
        [
            (None, Some("Left the harbor".into())),
            (Some("Draft".into()), None)
        ]
    );
}

#[gpui::test]
fn screen_readers_press_the_number_steppers(cx: &mut TestAppContext) {
    use gpui::accesskit::Action;
    let value = Rc::new(Cell::new(Some(9.0)));
    let reported = Rc::default();
    let cx = mount(
        cx,
        number_input(&value, &reported, |input| {
            input.max(9.0).has_number_steppers(true)
        }),
    );
    let steppers: Vec<_> = written_nodes(cx)
        .into_iter()
        .filter(|node| node.role() == Role::Button)
        .map(|node| (node.supports_action(Action::Click), node.is_disabled()))
        .collect();
    assert_eq!(
        steppers,
        [(false, true), (true, false)],
        "up is at its limit, down is not"
    );
}

#[gpui::test]
fn the_wheel_steps_a_focused_number_input(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, number_input(&value, &reported, |input| input));
    activate(cx);
    let wheel = |cx: &mut VisualTestContext, dy: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(FIELD.0), px(FIELD.1)),
            delta: ScrollDelta::Pixels(point(px(0.0), px(dy))),
            ..Default::default()
        });
        draw(cx);
    };
    wheel(cx, 10.0);
    assert!(reported.borrow().is_empty(), "only a focused field steps");
    click(cx, FIELD.0, FIELD.1);
    wheel(cx, 10.0);
    wheel(cx, -10.0);
    wheel(cx, -10.0);
    assert_eq!(*reported.borrow(), [Some(6.0), Some(5.0), Some(4.0)]);
}

#[gpui::test]
fn number_steppers_step_and_a_hold_commits_once_on_release(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        number_input(&value, &reported, |input| {
            input.max(9.0).has_number_steppers(true)
        }),
    );
    activate(cx);

    click(cx, INCREMENT.0, INCREMENT.1);
    click(cx, DECREMENT.0, DECREMENT.1);
    assert_eq!(*reported.borrow(), [Some(6.0), Some(5.0)]);

    // Held, it repeats after 500ms, then every 250ms and faster, into a
    // draft of its own; the release commits where it got to.
    let at = point(px(INCREMENT.0), px(INCREMENT.1));
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    draw(cx);
    wait(cx, 500);
    wait(cx, 250);
    draw(cx);
    assert_eq!(reported.borrow().len(), 2, "a hold commits nothing yet");
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    draw(cx);
    assert_eq!(*reported.borrow(), [Some(6.0), Some(5.0), Some(7.0)]);

    // A held stepper stops at the bound.
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    draw(cx);
    wait(cx, 5000);
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    draw(cx);
    assert_eq!(reported.borrow().last(), Some(&Some(9.0)));
    // At the bound, the increment does nothing.
    let count = reported.borrow().len();
    cx.update(|window, cx| window.blur(cx));
    click(cx, INCREMENT.0, INCREMENT.1);
    assert_eq!(reported.borrow().len(), count);
    let focused = |cx: &mut VisualTestContext| cx.update(|window, cx| window.focused(cx).is_some());
    assert!(!focused(cx), "and leaves focus alone");
    click(cx, DECREMENT.0, DECREMENT.1);
    assert!(focused(cx), "a step takes it to the field");
}

#[gpui::test]
fn the_clear_button_empties_a_number_input(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        number_input(&value, &reported, |input| input.has_clear(true)),
    );
    // The 20px button ends at the field's inline padding.
    click(cx, 217.0, FIELD.1);
    assert_eq!(*reported.borrow(), [None]);
    // The field took focus, so a typed number commits on Enter.
    cx.simulate_input("3");
    draw(cx);
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [None, Some(3.0)]);
}

#[gpui::test]
fn a_number_input_shows_its_format_at_rest(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        number_input(&value, &reported, |input| {
            input.format_value(|v| format!("{v} items").into())
        }),
    );
    activate(cx);
    // Focused, the plain number is what Enter commits after an edit.
    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.simulate_input("0");
    draw(cx);
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [Some(50.0)]);
}

/// The plain number takes the format's place as Tab enters, still selected.
#[gpui::test]
fn tab_selects_the_plain_number_of_a_formatted_field(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(
        cx,
        number_input(&value, &reported, |input| {
            input.format_value(|v| format!("{v} items").into())
        }),
    );
    activate(cx);
    press_settled(cx, "tab");
    cx.simulate_input("7");
    draw(cx);
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [Some(7.0)]);
}

/// Moves the caret to the end of a multi-line field.
const TO_END: &str = if cfg!(target_os = "macos") {
    "cmd-down"
} else {
    "ctrl-end"
};

/// A text area whose value lives in `value`; `accept` decides whether an
/// edit is stored. Reports every edit to `reported`.
fn text_area(
    value: &Rc<RefCell<SharedString>>,
    reported: &Rc<RefCell<Vec<SharedString>>>,
    accept: bool,
    configure: impl Fn(TextArea) -> TextArea + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (value, reported) = (value.clone(), reported.clone());
    move || {
        let (store, reported) = (value.clone(), reported.clone());
        configure(
            TextArea::new("bio", "Bio")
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

#[gpui::test]
fn a_new_keyboard_trait_keeps_the_text_and_focus(cx: &mut TestAppContext) {
    // gpui-base fixes the traits when it builds an engine, so the field
    // builds a new one for them.
    let hint = Rc::new(Cell::new(EnterKeyHint::Search));
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        text_input(&value, &reported, true, {
            let hint = hint.clone();
            move |input| input.enter_key_hint(hint.get())
        }),
    );
    click(cx, FIELD.0, FIELD.1);
    hint.set(EnterKeyHint::Send);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "end");
    cx.simulate_input("a");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(&*value.borrow(), "Ada");
}

#[gpui::test]
fn an_autofocused_field_takes_focus_once(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        text_input(&value, &reported, true, |input| input.autofocus(true)),
    );
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "end");
    cx.simulate_input("a");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(&*value.borrow(), "Ada", "typing reaches the field");

    cx.update(|window, cx| window.blur(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_input("m");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(&*value.borrow(), "Ada", "it does not take focus back");
}

#[gpui::test]
fn text_area_reports_focus_blur_and_paste(cx: &mut TestAppContext) {
    let events = Rc::new(RefCell::new(Vec::<String>::new()));
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        text_area(&value, &reported, true, {
            let events = events.clone();
            move |area| {
                let (focus, blur, paste) = (events.clone(), events.clone(), events.clone());
                area.on_focus(move |_, _, _| focus.borrow_mut().push("focus".into()))
                    .on_blur(move |_, _, _| blur.borrow_mut().push("blur".into()))
                    .on_paste(move |text, _, _| paste.borrow_mut().push(format!("paste {text}")))
            }
        }),
    );
    activate(cx);
    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("a".into())));
    press(
        cx,
        if cfg!(target_os = "macos") {
            "cmd-v"
        } else {
            "ctrl-v"
        },
    );
    assert_eq!(&*value.borrow(), "Ada", "the paste goes ahead");
    cx.update(|window, cx| {
        window.blur(cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(*events.borrow(), ["focus", "paste a", "blur"]);
}

#[gpui::test]
fn text_area_reports_typed_lines(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, text_area(&value, &reported, true, |area| area));

    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.simulate_input("a");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // Enter starts a new line rather than submitting.
    press(cx, "enter");
    cx.simulate_input("b");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(&*value.borrow(), "Ada\nb");
    press(cx, "backspace");
    assert_eq!(*reported.borrow(), ["Ada", "Ada\n", "Ada\nb", "Ada\n"]);
}

#[gpui::test]
fn text_area_is_controlled(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, text_area(&value, &reported, false, |area| area));

    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.simulate_input("a");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "end");
    cx.simulate_input("m");
    assert_eq!(*reported.borrow(), ["Ada", "Adm"]);

    *value.borrow_mut() = "Grace\nHopper".into();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, TO_END);
    cx.simulate_input("s");
    assert_eq!(*reported.borrow(), ["Ada", "Adm", "Grace\nHoppers"]);
}

#[gpui::test]
fn disabled_and_read_only_text_areas_do_not_change(cx: &mut TestAppContext) {
    for read_only in [false, true] {
        let value = Rc::new(RefCell::new(SharedString::from("Ada")));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let cx = mount(
            cx,
            text_area(&value, &reported, true, move |area| {
                area.disabled(!read_only).read_only(read_only)
            }),
        );

        click(cx, FIELD.0, FIELD.1);
        press(cx, "end");
        cx.simulate_input("x");
        press(cx, "enter");
        press(cx, "backspace");
        assert_eq!(&*value.borrow(), "Ada", "read only: {read_only}");
        assert!(reported.borrow().is_empty(), "read only: {read_only}");
    }
}

#[gpui::test]
fn tab_moves_focus_out_of_a_text_area(cx: &mut TestAppContext) {
    // As a <textarea>: Tab moves focus on instead of indenting, through the
    // window root that `open_window` adds, or on its own without one.
    for in_root in [false, true] {
        let value = Rc::new(RefCell::new(SharedString::from("Ada")));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let clicks = Rc::new(Cell::new(0));
        let area = text_area(&value, &reported, true, |area| area);
        let build = {
            let clicks = clicks.clone();
            move || {
                let clicks = clicks.clone();
                div()
                    .flex()
                    .flex_col()
                    .child(area())
                    .child(
                        Button::new("save", "Save")
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                    )
                    .into_any_element()
            }
        };
        let cx = if in_root {
            mount_in_root(cx, build)
        } else {
            mount(cx, build)
        };

        click(cx, FIELD.0, FIELD.1);
        press(cx, "tab");
        press(cx, "space");
        assert_eq!(clicks.get(), 1, "in root: {in_root}");
        // Without a root nothing in the window handles Shift-Tab on the
        // button, so only the root brings focus back.
        if in_root {
            press(cx, "shift-tab");
            press(cx, TO_END);
            cx.simulate_input("!");
            assert_eq!(*reported.borrow(), ["Ada!"]);
        }
    }
}

#[gpui::test]
fn indeterminate_progress_bar_animates_and_respects_reduced_motion(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        ProgressBar::new("loading", "Loading")
            .indeterminate(true)
            .into_any_element()
    });
    // A frame later the slide has moved; under reduced motion the fill spans
    // the track and only pulses.
    let fill_bounds = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .rendered_scene()
                .quads
                .iter()
                .filter(|q| q.bounds.size.height.0 <= 8.0 * window.scale_factor() + 0.01)
                .map(|q| q.bounds)
                .collect::<Vec<_>>()
        })
    };
    let first = fill_bounds(cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    let later = fill_bounds(cx);
    assert_ne!(first, later, "the indeterminate fill should slide");

    cx.update(|_, cx| cx.set_reduce_motion(true));
    let reduced = fill_bounds(cx);
    assert!(
        reduced
            .windows(2)
            .all(|w| w[0].size.width == w[1].size.width),
        "under reduced motion the fill spans the track: {reduced:?}"
    );
    // The fill is over the track; its opacity goes down for two seconds, to
    // 84%, and back up for two.
    let fill = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let quads = &window.rendered_scene().quads;
            quads.last().unwrap().background.as_solid().unwrap().a
        })
    };
    cx.executor().advance_clock(Duration::from_millis(3600));
    let full = fill(cx);
    cx.executor().advance_clock(Duration::from_millis(2000));
    assert!((fill(cx) / full - 0.84).abs() < 1e-3);
    cx.executor().advance_clock(Duration::from_millis(2000));
    assert!((fill(cx) - full).abs() < 1e-3);
}

#[gpui::test]
fn status_dot_pulses_unless_motion_is_reduced_and_explains_itself_on_hover(
    cx: &mut TestAppContext,
) {
    let cx = mount_in_root(cx, || {
        div()
            .p(px(20.0))
            .child(
                StatusDot::new("live", StatusDotVariant::Success, "Live")
                    .pulsing(true)
                    .tooltip("Streaming now"),
            )
            .into_any_element()
    });
    // The dot's opacity: its 8-pixel quad's alpha.
    let alpha = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            window
                .rendered_scene()
                .quads
                .iter()
                .find(|q| (q.bounds.size.width.0 / scale - 8.0).abs() < 0.01)
                .and_then(|q| q.background.as_solid())
                .map(|c| c.a)
                .expect("the dot paints")
        })
    };
    let rest = alpha(cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1000));
    let mid = alpha(cx);
    assert!(
        rest - mid > 0.4,
        "a second in, the pulse dims it to half: {rest} -> {mid}"
    );

    cx.update(|_, cx| cx.set_reduce_motion(true));
    assert!((alpha(cx) - rest).abs() < 1e-4, "reduced motion holds it");

    assert!(tooltip_surface(cx).is_none());
    hover(cx, 24.0, 24.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the tooltip shows on hover");
}

#[gpui::test]
fn skeleton_pulses_after_its_delay_unless_motion_is_reduced(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        Skeleton::new("line")
            .width(px(200.0))
            .height(px(20.0))
            .index(2)
            .into_any_element()
    });
    let alpha = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            let skeleton = cx.tokens().color.skeleton.hsla().a;
            window
                .rendered_scene()
                .quads
                .iter()
                .find(|q| (q.bounds.size.width.0 / scale - 200.0).abs() < 0.01)
                .and_then(|q| q.background.as_solid())
                .map(|c| c.a / skeleton)
                .expect("the skeleton paints")
        })
    };
    assert!((alpha(cx) - 0.25).abs() < 1e-3, "it rests at a quarter");
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1150));
    assert!(
        (alpha(cx) - 0.25).abs() < 1e-3,
        "index 2 waits 1.2 s before pulsing"
    );
    let period = cx.update(|_, cx| cx.tokens().motion.duration.medium_max);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(50) + period / 2);
    assert!(
        (alpha(cx) - 0.625).abs() < 1e-3,
        "half way up it is at the sixth step"
    );
    cx.update(|_, cx| cx.set_reduce_motion(true));
    assert!((alpha(cx) - 0.25).abs() < 1e-3, "reduced motion holds it");
}

#[gpui::test]
fn skeletons_redraw_their_view_only_when_they_step(cx: &mut TestAppContext) {
    let renders = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let renders = renders.clone();
        move || {
            renders.set(renders.get() + 1);
            div()
                .children(
                    (0..8_u32)
                        .map(|line| Skeleton::new(("line", line)).height(px(10.0)).index(line)),
                )
                .into_any_element()
        }
    });
    let run = |cx: &mut VisualTestContext, millis: u32| {
        let before = renders.get();
        for _ in 0..millis {
            cx.executor().advance_clock(Duration::from_millis(1));
            cx.update(|window, cx| window.simulate_next_frame(cx));
            cx.run_until_parked();
        }
        renders.get() - before
    };
    assert_eq!(run(cx, 900), 0, "nothing changes before the pulse starts");
    run(cx, 1000);
    let redraws = run(cx, 1000);
    assert!(
        (15..=61).contains(&redraws),
        "eight staggered skeletons redraw together ({redraws} times a second)"
    );
    cx.update(|_, cx| cx.set_reduce_motion(true));
    run(cx, 1);
    assert_eq!(run(cx, 1000), 0, "reduced motion holds them still");
}

/// An endless animation redraws its view while it shows, and not while it is
/// scrolled out of view.
#[gpui::test]
fn an_animation_out_of_view_redraws_nothing(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatMessageMetadata, ChatMessageStatus};
    let busy: [(&str, fn() -> AnyElement); 5] = [
        ("dot", || {
            StatusDot::new("dot", StatusDotVariant::Success, "Live")
                .pulsing(true)
                .into_any_element()
        }),
        ("bar", || {
            ProgressBar::new("bar", "Loading")
                .indeterminate(true)
                .into_any_element()
        }),
        ("skeleton", || {
            Skeleton::new("line").height(px(10.0)).into_any_element()
        }),
        ("message", || {
            ChatMessageMetadata::new("message")
                .status(ChatMessageStatus::Sending)
                .into_any_element()
        }),
        // GPUI turns it without a redraw otherwise.
        ("spinner under reduced motion", || {
            Spinner::new("spinner").into_any_element()
        }),
    ];
    let (renders, which) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let handle = ScrollHandle::new();
    let cx = mount(cx, {
        let (renders, which, handle) = (renders.clone(), which.clone(), handle.clone());
        move || {
            renders.set(renders.get() + 1);
            let rows = div()
                .child(div().h(px(40.0)).child(busy[which.get()].1()))
                .child(div().h(px(900.0)));
            scrolled(&handle, rows)
        }
    });
    let redraws = |cx: &mut VisualTestContext, scroll: f32| {
        handle.set_offset(point(px(0.0), px(-scroll)));
        cx.update(|window, _| window.refresh());
        let mut before = 0;
        for frame in 0..200 {
            if frame == 100 {
                before = renders.get();
            }
            cx.executor().advance_clock(Duration::from_millis(16));
            cx.update(|window, cx| window.simulate_next_frame(cx));
            cx.run_until_parked();
        }
        renders.get() - before
    };
    for (index, (name, _)) in busy.iter().enumerate() {
        which.set(index);
        cx.update(|_, cx| cx.set_reduce_motion(name.contains("reduced")));
        let seen = redraws(cx, 0.0);
        assert!(seen >= 20, "{name} moves in view: {seen}");
        assert_eq!(redraws(cx, 300.0), 0, "{name} is out of view");
        assert!(redraws(cx, 0.0) >= 20, "{name} goes on once back");
    }
}

#[gpui::test]
fn stack_spaces_its_children_and_scrolls_what_overflows(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        let block = |width: f32| {
            StackItem::new().child(div().w(px(width)).h(px(30.0)).bg(gpui_asterism::red()))
        };
        VStack::new()
            .gap(SpacingStep::S2)
            .padding(SpacingStep::S1)
            .h(px(90.0))
            .scrollable("blocks")
            .children([51.0, 52.0, 53.0].map(block))
            .into_any_element()
    });
    let tops = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            [51.0, 52.0, 53.0].map(|width: f32| {
                window
                    .rendered_scene()
                    .quads
                    .iter()
                    .find(|q| (q.bounds.size.width.0 / scale - width).abs() < 0.01)
                    .map(|q| q.bounds.origin.y.0 / scale)
                    .expect("each block paints")
            })
        })
    };
    let (gap, padding) = cx.update(|_, cx| (cx.tokens().space.s2, cx.tokens().space.s1));
    let before = tops(cx);
    assert!(
        (before[1] - before[0] - (30.0 + gap)).abs() < 0.01,
        "a gap apart"
    );
    assert!((before[2] - before[1] - (30.0 + gap)).abs() < 0.01);
    let origin = before[0] - padding;
    cx.simulate_event(ScrollEvent {
        position: point(px(20.0), px(origin + 45.0)),
        delta: ScrollDelta::Pixels(point(px(0.0), px(-20.0))),
        ..Default::default()
    });
    let after = tops(cx);
    for (b, a) in before.iter().zip(after) {
        assert!(
            (b - a - 20.0).abs() < 0.01,
            "the overflow scrolls: {before:?} -> {after:?}"
        );
    }
}
/// Whether the `width`-wide marker block paints.
fn shows_block(cx: &mut VisualTestContext, width: f32) -> bool {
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

fn marker(width: f32) -> impl IntoElement {
    div().w(px(width)).h(px(10.0)).bg(gpui_asterism::red())
}

#[gpui::test]
fn collapsible_toggles_its_content_unless_disabled(cx: &mut TestAppContext) {
    let reports = Rc::new(RefCell::new(Vec::new()));
    let disabled = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let (reports, disabled) = (reports.clone(), disabled.clone());
        move || {
            let reports = reports.clone();
            Collapsible::new("shipping", "Shipping")
                .disabled(disabled.get())
                .on_open_change(move |open, _, _| reports.borrow_mut().push(*open))
                .child(marker(41.0))
                .into_any_element()
        }
    });
    assert!(shows_block(cx, 41.0), "it starts open");
    click(cx, 10.0, 10.0);
    assert!(!shows_block(cx, 41.0), "a click on the trigger closes it");
    press(cx, "tab");
    press(cx, "enter");
    assert!(
        shows_block(cx, 41.0),
        "Enter on the focused trigger opens it"
    );
    assert_eq!(*reports.borrow(), [false, true]);

    disabled.set(true);
    click(cx, 10.0, 10.0);
    assert!(shows_block(cx, 41.0), "a disabled trigger does nothing");
    assert_eq!(reports.borrow().len(), 2);
}

#[gpui::test]
fn closing_a_collapsible_brings_focus_back_from_its_content(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let cx = mount_in_root(cx, {
        let open = open.clone();
        move || {
            div()
                .child(
                    Collapsible::new("shipping", "Shipping")
                        .open(open.get())
                        .child(Button::new("track", "Track")),
                )
                .child(Button::new("after", "After"))
                .into_any_element()
        }
    });
    activate(cx);
    let set = |cx: &mut VisualTestContext, to: bool| {
        open.set(to);
        cx.update(|window, _| window.refresh());
        settle(cx);
        focused_label(cx)
    };
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    assert_eq!(focused_label(cx).as_deref(), Some("Track"));
    assert_eq!(set(cx, false).as_deref(), Some("Shipping"));
    // Focus elsewhere stays there.
    assert_eq!(set(cx, true).as_deref(), Some("Shipping"));
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    assert_eq!(set(cx, false).as_deref(), Some("After"));
}

#[gpui::test]
fn a_disabled_collapsible_brings_focus_back_too(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let cx = mount_in_root(cx, {
        let open = open.clone();
        move || {
            Collapsible::new("shipping", "Shipping")
                .disabled(true)
                .open(open.get())
                .child(Button::new("track", "Track"))
                .into_any_element()
        }
    });
    activate(cx);
    press_settled(cx, "tab");
    assert_eq!(focused_label(cx).as_deref(), Some("Track"));
    open.set(false);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(focused_label(cx).as_deref(), Some("Shipping"));
}

#[gpui::test]
fn controlled_collapsible_only_reports(cx: &mut TestAppContext) {
    let reports = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, {
        let reports = reports.clone();
        move || {
            let reports = reports.clone();
            Collapsible::new("shipping", "Shipping")
                .open(false)
                .on_open_change(move |open, _, _| reports.borrow_mut().push(*open))
                .child(marker(41.0))
                .into_any_element()
        }
    });
    assert!(!shows_block(cx, 41.0));
    click(cx, 10.0, 10.0);
    assert!(!shows_block(cx, 41.0), "the caller keeps it closed");
    assert_eq!(*reports.borrow(), [true]);
}

fn faq(
    kind: CollapsibleGroupType,
    reports: &Rc<RefCell<Vec<Vec<SharedString>>>>,
) -> impl Fn() -> AnyElement + 'static {
    let reports = reports.clone();
    move || {
        let reports = reports.clone();
        CollapsibleGroup::new("faq")
            .kind(kind)
            .default_value([SharedString::from("a")])
            .on_change(move |open, _, _| reports.borrow_mut().push(open.to_vec()))
            .child(
                Collapsible::new("a", "Shipping")
                    .value("a")
                    .child(marker(41.0)),
            )
            .child(
                Collapsible::new("b", "Returns")
                    .value("b")
                    .child(marker(42.0)),
            )
            .child(Collapsible::new("c", "Warranty").child(marker(43.0)))
            .into_any_element()
    }
}

#[gpui::test]
fn a_single_collapsible_group_keeps_one_item_open(cx: &mut TestAppContext) {
    let reports = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, faq(CollapsibleGroupType::Single, &reports));
    assert!(shows_block(cx, 41.0) && !shows_block(cx, 42.0));
    assert!(shows_block(cx, 43.0), "an unvalued item opens on its own");
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert!(!shows_block(cx, 41.0), "opening one closes the other");
    assert!(shows_block(cx, 42.0) && shows_block(cx, 43.0));
    press(cx, "enter");
    assert!(!shows_block(cx, 42.0), "the open one closes again");
    assert_eq!(
        *reports.borrow(),
        [vec![SharedString::from("b")], Vec::new()]
    );
}

#[gpui::test]
fn a_multiple_collapsible_group_opens_items_together(cx: &mut TestAppContext) {
    let reports = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, faq(CollapsibleGroupType::Multiple, &reports));
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert!(shows_block(cx, 41.0) && shows_block(cx, 42.0));
    press(cx, "tab");
    press(cx, "enter");
    assert!(!shows_block(cx, 43.0), "the unvalued item toggles alone");
    assert!(shows_block(cx, 41.0) && shows_block(cx, 42.0));
    assert_eq!(
        *reports.borrow(),
        [vec![SharedString::from("a"), SharedString::from("b")]]
    );
}
#[gpui::test]
fn link_opens_its_url_runs_its_action_and_underlines_on_hover(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let disabled = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let (clicks, disabled) = (clicks.clone(), disabled.clone());
        move || {
            let clicks = clicks.clone();
            Link::new("docs", "Documentation")
                .href("https://example.com/docs")
                .disabled(disabled.get())
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element()
        }
    });
    let underlines = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.rendered_scene().underlines.len()
        })
    };
    hover(cx, 290.0, 290.0);
    assert_eq!(underlines(cx), 0, "no underline at rest");
    hover(cx, 10.0, 10.0);
    assert_eq!(underlines(cx), 1, "one underline on hover");

    click(cx, 10.0, 10.0);
    assert_eq!(clicks.get(), 1);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));

    disabled.set(true);
    hover(cx, 12.0, 10.0);
    assert_eq!(underlines(cx), 0, "a disabled link does not underline");
    click(cx, 10.0, 10.0);
    assert_eq!(clicks.get(), 1, "nor run its action");
}

/// A popover whose content records each frame it paints in.
fn popover(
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

/// Whether the popover's content shows. A popup shows its content from the
/// frame after it opens, so this draws twice.
fn popover_shown(cx: &mut VisualTestContext, painted: &Cell<bool>) -> bool {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    painted.set(false);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    painted.get()
}

#[gpui::test]
fn popover_opens_from_its_trigger_and_dismisses(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let cx = mount(cx, popover(&painted, |popover| popover));
    assert!(!popover_shown(cx, &painted));

    click(cx, 10.0, 10.0);
    assert!(
        popover_shown(cx, &painted),
        "a click on the trigger opens it"
    );
    press(cx, "escape");
    assert!(!popover_shown(cx, &painted), "Escape closes it");

    click(cx, 10.0, 10.0);
    assert!(popover_shown(cx, &painted));
    click(cx, 290.0, 290.0);
    assert!(!popover_shown(cx, &painted), "a click outside closes it");
}

#[gpui::test]
fn a_popover_opens_on_a_whole_click(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let cx = mount(cx, popover(&painted, |popover| popover));
    let on = point(px(10.0), px(10.0));
    let off = point(px(290.0), px(290.0));
    let none = Modifiers::default();
    // Let go elsewhere, the press opens nothing.
    cx.simulate_mouse_down(on, MouseButton::Left, none);
    assert!(!popover_shown(cx, &painted));
    cx.simulate_mouse_move(off, Some(MouseButton::Left), none);
    cx.simulate_mouse_up(off, MouseButton::Left, none);
    assert!(!popover_shown(cx, &painted));
    cx.simulate_mouse_down(on, MouseButton::Left, none);
    cx.simulate_mouse_up(on, MouseButton::Left, none);
    assert!(popover_shown(cx, &painted));
    // The press on the trigger dismisses it, and its click leaves it so,
    // however long the press lasts.
    cx.simulate_mouse_down(on, MouseButton::Left, none);
    assert!(!popover_shown(cx, &painted));
    cx.simulate_mouse_up(on, MouseButton::Left, none);
    assert!(!popover_shown(cx, &painted));
    click(cx, 10.0, 10.0);
    assert!(popover_shown(cx, &painted));
}

#[gpui::test]
fn what_opens_a_popup_says_it_can_be_clicked(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(DropdownMenu::new("menu").button(Button::new("menu-button", "Actions")))
            .child(Popover::new("popover", Button::new("more", "More")))
            .child(Popover::new(
                "busy",
                Button::new("busy-button", "Busy").loading(true),
            ))
            .child(Selector::new("fruit", "Fruit").options(["Apple"]))
            .child(
                Selector::new("off", "Off")
                    .options(["Apple"])
                    .disabled(true),
            )
            .child(Breadcrumbs::new("path").child(
                BreadcrumbItem::new("projects", "Projects").menu([DropdownMenuItem::new("Alpha")]),
            ))
            .child(TopNav::new("nav").child(TopNavMenu::new("products", "Products")))
            .into_any_element()
    });
    for (label, clickable) in [
        ("Actions", true),
        ("More", true),
        ("Busy", false),
        ("Fruit", true),
        ("Off", false),
        ("Projects", true),
        ("Products", true),
    ] {
        let node = written_node(cx, label);
        let says = node.supports_action(gpui::accesskit::Action::Click);
        assert_eq!(says, clickable, "{label}");
    }
}

#[gpui::test]
fn a_popover_that_ignores_outside_clicks_closes_on_its_trigger(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let cx = mount(
        cx,
        popover(&painted, |popover| popover.light_dismiss(false)),
    );
    for shown in [true, false, true] {
        click(cx, 10.0, 10.0);
        assert_eq!(popover_shown(cx, &painted), shown);
    }
}

#[gpui::test]
fn popover_without_light_dismiss_stays_open_on_outside_clicks(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let cx = mount(
        cx,
        popover(&painted, |popover| popover.light_dismiss(false)),
    );

    click(cx, 10.0, 10.0);
    assert!(popover_shown(cx, &painted));
    click(cx, 290.0, 290.0);
    assert!(popover_shown(cx, &painted));
    press(cx, "escape");
    assert!(!popover_shown(cx, &painted));
}

/// The tops of an open popover's surface and of a secondary Button below
/// the trigger (the close button; the trigger is one too).
fn popover_and_close_button_tops(cx: &mut VisualTestContext) -> (Option<f32>, Option<f32>) {
    let surface = layer_surface(cx, |t| t.color.background_popover).map(|(_, y)| y);
    let button = cx.update(|window, cx| {
        let fill = cx.tokens().color.neutral.hsla();
        window.rendered_scene().quads.iter().find_map(|q| {
            let y = q.bounds.origin.y.0 / window.scale_factor();
            (q.background.as_solid() == Some(fill) && y > 0.0).then_some(y)
        })
    });
    (surface, button)
}

/// Opens a popover by pointer and presses Tab once, returning the tops of
/// its surface and of the close button by then.
fn tab_into_popover<'a>(
    cx: &'a mut TestAppContext,
    painted: &Rc<Cell<bool>>,
    close_button: bool,
) -> (&'a mut VisualTestContext, Option<f32>, Option<f32>) {
    let cx = mount_in_root(
        cx,
        popover(painted, move |popover| {
            popover.has_close_button(close_button)
        }),
    );
    activate(cx);
    click(cx, 10.0, 10.0);
    let fast_max = cx.update(|_, cx| cx.tokens().motion.duration.fast_max.as_millis() as u64);
    wait(cx, fast_max);
    let (surface, button) = popover_and_close_button_tops(cx);
    assert!(surface.is_some(), "it opens");
    assert_eq!(button, None, "the close button hides until focused");
    press(cx, "tab");
    let (surface, button) = popover_and_close_button_tops(cx);
    (cx, surface, button)
}

#[gpui::test]
fn tab_past_the_popover_content_reaches_a_close_button(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let (cx, surface, button) = tab_into_popover(cx, &painted, true);
    let (Some(surface), Some(button)) = (surface, button) else {
        panic!("Tab shows the close button");
    };
    assert!(button > surface, "it shows below the surface");
    press(cx, "enter");
    assert!(!popover_shown(cx, &painted), "it closes the popover");
}

#[gpui::test]
fn a_popover_can_leave_out_its_close_button(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let (_, _, button) = tab_into_popover(cx, &painted, false);
    assert_eq!(button, None);
}

#[gpui::test]
fn controlled_popover_reports_requests(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let painted = Rc::new(Cell::new(false));
    let cx = mount(
        cx,
        popover(&painted, {
            let (open, requests) = (open.clone(), requests.clone());
            move |popover| {
                let requests = requests.clone();
                popover
                    .open(open.get())
                    .on_open_change(move |next, _, _| requests.borrow_mut().push(*next))
            }
        }),
    );

    click(cx, 10.0, 10.0);
    assert_eq!(*requests.borrow(), [true]);
    assert!(!popover_shown(cx, &painted), "it shows what `open` says");

    open.set(true);
    assert!(popover_shown(cx, &painted));
    press(cx, "escape");
    assert_eq!(*requests.borrow(), [true, false]);
    assert!(popover_shown(cx, &painted));
}

/// A dialog whose open state is `open`, reporting each request to close it
/// into `requests`, with a header close button when `close_button`.
fn dialog(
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

#[gpui::test]
fn dialog_dismissal_follows_its_purpose(cx: &mut TestAppContext) {
    for (purpose, escape, backdrop) in [
        (DialogPurpose::Info, true, true),
        (DialogPurpose::Form, true, false),
        (DialogPurpose::Required, false, false),
    ] {
        let open = Rc::new(Cell::new(true));
        let requests = Rc::new(RefCell::new(Vec::new()));
        let cx = mount_in_root(cx, dialog(&open, &requests, purpose, false));
        activate(cx);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        press(cx, "escape");
        assert_eq!(open.get(), !escape, "{purpose:?}: Escape");
        open.set(true);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        click(cx, 2.0, 299.0);
        assert_eq!(
            open.get(),
            !backdrop,
            "{purpose:?}: a click on the backdrop"
        );
        open.set(true);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        press(cx, "enter");
        assert!(open.get(), "{purpose:?}: Enter does not close a dialog");
        let expected: Vec<bool> = [escape, backdrop]
            .into_iter()
            .filter(|&closed| closed)
            .map(|_| false)
            .collect();
        assert_eq!(*requests.borrow(), expected, "{purpose:?}");
    }
}

#[gpui::test]
fn enter_presses_the_focused_button_in_a_dialog(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, dialog(&open, &requests, DialogPurpose::Info, true));
    activate(cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // The header's close button is the dialog's one tab stop.
    press(cx, "tab");
    press(cx, "enter");
    assert!(!open.get(), "Enter on the close button closes it");
    assert_eq!(*requests.borrow(), [false]);
}
#[gpui::test]
fn a_dialog_traps_focus_and_gives_it_back(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, dialog(&open, &requests, DialogPurpose::Info, true));
    activate(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert!(open.get(), "the focused opener opens it");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // Focus moved into the dialog; Tab stays inside, on its close button.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "space");
    assert!(!open.get(), "the header's close button closes it");
    assert_eq!(*requests.borrow(), [false]);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "enter");
    assert!(open.get(), "focus went back to the opener");
}

/// A dialog that the page removes to close it, holding a popover and a
/// button that goes away when pressed.
fn removable_dialog(open: &Rc<Cell<bool>>) -> impl Fn() -> AnyElement + 'static {
    let open = open.clone();
    let has_button = Rc::new(Cell::new(true));
    move || {
        let (opens, closes) = (open.clone(), open.clone());
        let goes = has_button.clone();
        div()
            .size_full()
            .child(Button::new("opener", "Open").on_click(move |_, _, _| opens.set(true)))
            .when(open.get(), |this| {
                this.child(
                    Dialog::new("dialog")
                        .open(true)
                        .width(px(200.0))
                        .on_open_change(move |open, _, _| closes.set(*open))
                        .child(
                            Popover::new("popover", Button::new("more", "More"))
                                .content(Button::new("details", "Details")),
                        )
                        .when(has_button.get(), |this| {
                            this.child(Button::new("once", "Once").on_click(move |_, _, _| {
                                goes.set(false);
                            }))
                        }),
                )
            })
            .child(ToastViewport::new())
            .into_any_element()
    }
}

#[gpui::test]
fn a_backdrop_press_begins_and_ends_there_and_closes_one_layer(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let cx = mount_in_root(cx, removable_dialog(&open));
    activate(cx);
    settle(cx);
    let (outside, inside) = (point(px(4.0), px(290.0)), center_of_label(cx, "Once"));
    let inside = point(px(inside.0), px(inside.1 + 24.0));
    for (from, to) in [(inside, outside), (outside, inside)] {
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        settle(cx);
        assert!(open.get(), "a press from {from:?} to {to:?}");
    }
    let (x, y) = center_of_label(cx, "More");
    click(cx, x, y);
    settle(cx);
    let popovers = |cx: &mut VisualTestContext| {
        cx.update(|window, _| window.find_all_by_label("Details").len())
    };
    assert_eq!(popovers(cx), 1);
    click(cx, 4.0, 290.0);
    settle(cx);
    assert_eq!(popovers(cx), 0, "the first press closes the popover");
    assert!(open.get(), "and leaves the dialog");
    click(cx, 4.0, 290.0);
    assert!(!open.get(), "the next one closes it");
}

#[gpui::test]
fn a_dialog_takes_escape_and_returns_focus_wherever_it_went(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, removable_dialog(&open));
    activate(cx);
    press(cx, "tab");
    for tabs in 0..3 {
        press(cx, "enter");
        settle(cx);
        assert!(open.get());
        for _ in 0..tabs {
            press(cx, "tab");
        }
        press(cx, "escape");
        settle(cx);
        assert!(!open.get());
        let focused = focused_button(cx);
        assert_eq!(focused.as_deref(), Some("Open"), "after {tabs} tabs");
    }

    press(cx, "enter");
    settle(cx);
    let (x, y) = center_of_label(cx, "Once");
    click(cx, x, y);
    settle(cx);
    assert_eq!(focused_button(cx), None, "the focused button is gone");
    press(cx, "escape");
    assert!(!open.get(), "Escape still closes the dialog");
    settle(cx);
    assert_eq!(focused_button(cx).as_deref(), Some("Open"));

    press(cx, "enter");
    settle(cx);
    let error = ToastOptions::new("Offline").kind(ToastType::Error);
    cx.update(|_, cx| show_toast(error, cx));
    settle_toasts(cx);
    press(cx, "f6");
    let dismiss = Some("Dismiss notification");
    assert_eq!(focused_button(cx).as_deref(), dismiss);
    press(cx, "escape");
    assert!(!open.get(), "from a toast too");
}

#[gpui::test]
fn dismissing_toasts_hands_focus_on_and_then_back(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .size_full()
            .child(Button::new("page", "Page"))
            .child(ToastViewport::new())
            .into_any_element()
    });
    activate(cx);
    press(cx, "tab");
    for name in ["One", "Two", "Three"] {
        let toast = ToastOptions::new(name).kind(ToastType::Error);
        cx.update(|_, cx| show_toast(toast, cx));
        settle_toasts(cx);
    }
    assert_eq!(focused_button(cx).as_deref(), Some("Page"));
    // A click rather than F6 moves focus in.
    let closes = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            let mut closes: Vec<_> = window
                .find_all_by_label("Dismiss notification")
                .iter()
                .map(|close| (f32::from(close.bounds().center().y), close.focused()))
                .collect();
            closes.sort_by(|a, b| a.0.total_cmp(&b.0));
            closes
        })
    };
    let x = cx.update(|window, _| {
        let close = window.find_all_by_label("Dismiss notification")[0].bounds();
        f32::from(close.center().x)
    });
    let y = closes(cx)[1].0;
    click(cx, x, y);
    settle_toasts(cx);
    let focused = |cx: &mut VisualTestContext| {
        let closes = closes(cx).into_iter();
        closes
            .map(|(_, focused)| focused == Some(true))
            .collect::<Vec<_>>()
    };
    assert_eq!(focused(cx), [false, true], "the newer neighbor");
    press(cx, "enter");
    settle_toasts(cx);
    assert_eq!(focused(cx), [true], "the older one, with no newer left");
    press(cx, "enter");
    settle_toasts(cx);
    assert_eq!(shown_toasts(cx), 0);
    assert_eq!(focused_button(cx).as_deref(), Some("Page"));
}

/// An alert dialog whose open state is `open`, reporting each request to
/// close it into `requests` and counting its actions in `actions`, after a
/// button that opens it.
fn alert_dialog(
    open: &Rc<Cell<bool>>,
    requests: &Rc<RefCell<Vec<bool>>>,
    actions: &Rc<Cell<usize>>,
) -> impl Fn() -> AnyElement + 'static {
    let (open, requests, actions) = (open.clone(), requests.clone(), actions.clone());
    move || {
        let (store, requests, actions) = (open.clone(), requests.clone(), actions.clone());
        let opener = Button::new("opener", "Open").on_click({
            let open = open.clone();
            move |_, _, _| open.set(true)
        });
        div()
            .child(opener)
            .child(
                AlertDialog::new("alert", "Delete file?", "This cannot be undone.", "Delete")
                    .open(open.get())
                    .on_open_change(move |next, _, _| {
                        requests.borrow_mut().push(*next);
                        store.set(*next);
                    })
                    .on_action(move |_, _, _| actions.set(actions.get() + 1)),
            )
            .into_any_element()
    }
}

#[gpui::test]
fn an_alert_dialog_focuses_cancel_and_closes_only_when_asked(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let actions = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, alert_dialog(&open, &requests, &actions));
    activate(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert!(open.get());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // Cancel, the least destructive choice, has focus.
    press(cx, "space");
    assert_eq!((open.get(), actions.get()), (false, 0), "Space on Cancel");
    assert_eq!(*requests.borrow(), [false]);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "enter");
    assert!(open.get(), "focus went back to the opener");
    cx.update(|window, cx| window.draw(cx).clear(cx));

    // The action reports, and leaves closing to its handler.
    press(cx, "tab");
    press(cx, "space");
    assert_eq!((open.get(), actions.get()), (true, 1));
    // Neither Enter nor a click on the backdrop closes it; Escape does.
    press(cx, "enter");
    assert_eq!(actions.get(), 2, "Enter presses the focused action");
    click(cx, 2.0, 299.0);
    assert!(open.get(), "a click on the backdrop");
    press(cx, "escape");
    assert!(!open.get());
    assert_eq!(*requests.borrow(), [false, false]);
}

#[gpui::test]
fn a_narrow_alert_dialog_stacks_its_action_above_cancel(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let actions = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, alert_dialog(&open, &requests, &actions));
    cx.simulate_resize(gpui_asterism::size(px(500.0), px(600.0)));
    activate(cx);
    // The action button's fill spans the dialog's content width.
    let fill = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let error = cx.tokens().color.error.hsla();
        window
            .rendered_scene()
            .quads
            .iter()
            .find(|q| q.background.as_solid() == Some(error))
            .map(|q| q.bounds.map(|v| v.0 / scale))
    });
    let fill = fill.expect("the action button paints its fill");
    assert_eq!(fill.size.width, 400.0 - 32.0, "it fills the row");
    let (x, y) = (fill.center().x, fill.center().y);
    click(cx, x, y);
    assert_eq!(actions.get(), 1, "the action is first");
    // Cancel is a gap below it.
    click(cx, x, y + 40.0);
    assert_eq!(*requests.borrow(), [false]);
}

/// A drawer whose open state is `open`, reporting each request to close it
/// into `requests`, after a button that opens it and counts its presses in
/// `presses`. `configure` sets the drawer up.
fn drawer(
    open: &Rc<Cell<bool>>,
    requests: &Rc<RefCell<Vec<bool>>>,
    presses: &Rc<Cell<usize>>,
    configure: impl Fn(Drawer) -> Drawer + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (open, requests, presses) = (open.clone(), requests.clone(), presses.clone());
    move || {
        let (store, requests) = (open.clone(), requests.clone());
        let report = move |next: &bool, _: &mut Window, _: &mut gpui_asterism::App| {
            requests.borrow_mut().push(*next);
            store.set(*next);
        };
        let opener = Button::new("opener", "Open").on_click({
            let (open, presses) = (open.clone(), presses.clone());
            move |_, _, _| {
                presses.set(presses.get() + 1);
                open.set(true);
            }
        });
        let close = report.clone();
        div()
            .child(opener)
            .child(configure(
                Drawer::new("drawer", "Details")
                    .open(open.get())
                    .on_open_change(report)
                    .child(
                        DrawerHeader::new("header", "web-01")
                            .on_open_change(move |next, window, cx| close(next, window, cx)),
                    )
                    .child(Text::new("Healthy since this morning.")),
            ))
            .into_any_element()
    }
}

/// The drawer's panel: the widest window-tall quad in the surface color.
fn drawer_panel(cx: &mut VisualTestContext) -> Option<gpui_asterism::Bounds<f32>> {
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

#[gpui::test]
fn drawer_dismissal_follows_its_purpose(cx: &mut TestAppContext) {
    for (purpose, escape, scrim) in [
        (DialogPurpose::Info, true, true),
        (DialogPurpose::Form, true, false),
        (DialogPurpose::Required, false, false),
    ] {
        let open = Rc::new(Cell::new(true));
        let requests = Rc::new(RefCell::new(Vec::new()));
        let presses = Rc::new(Cell::new(0));
        let cx = mount_in_root(
            cx,
            drawer(&open, &requests, &presses, move |d| d.purpose(purpose)),
        );
        cx.simulate_resize(gpui_asterism::size(px(1000.0), px(600.0)));
        activate(cx);
        press(cx, "escape");
        assert_eq!(open.get(), !escape, "{purpose:?}: Escape");
        open.set(true);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        click(cx, 20.0, 300.0);
        assert_eq!(open.get(), !scrim, "{purpose:?}: a click on the scrim");
        assert_eq!(presses.get(), 0, "{purpose:?}: the scrim holds the page");
        open.set(true);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        click(cx, 800.0, 300.0);
        press(cx, "enter");
        assert!(
            open.get(),
            "{purpose:?}: a click inside or Enter does not close it"
        );
        let expected: Vec<bool> = [escape, scrim]
            .into_iter()
            .filter(|&closed| closed)
            .map(|_| false)
            .collect();
        assert_eq!(*requests.borrow(), expected, "{purpose:?}");
    }
}

#[gpui::test]
fn an_open_drawer_given_its_scrim_takes_focus(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let scrim = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let scrim = scrim.clone();
        drawer(&open, &Rc::default(), &Rc::default(), move |d| {
            d.has_scrim(scrim.get())
        })
    });
    cx.simulate_resize(gpui_asterism::size(px(1000.0), px(600.0)));
    activate(cx);
    click(cx, 20.0, 15.0);
    wait(cx, 1000);
    settle(cx);
    assert!(open.get());
    assert_eq!(focused_node(cx).as_deref(), Some("Open"));
    scrim.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    settle(cx);
    assert_ne!(focused_node(cx).as_deref(), Some("Open"));
    press_settled(cx, "escape");
    assert!(!open.get());
    assert_eq!(focused_node(cx).as_deref(), Some("Open"));
}

#[gpui::test]
fn a_drawer_takes_focus_slides_out_and_gives_it_back(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, drawer(&open, &requests, &presses, |d| d));
    cx.simulate_resize(gpui_asterism::size(px(1000.0), px(600.0)));
    activate(cx);
    assert_eq!(drawer_panel(cx), None, "a closed drawer draws nothing");
    press(cx, "tab");
    press(cx, "enter");
    assert!(open.get(), "the focused opener opens it");
    wait(cx, 1000);
    let panel = drawer_panel(cx).expect("the open drawer's panel");
    assert_eq!(
        (panel.origin.x + panel.size.width, panel.size.width),
        (1000.0, 400.0),
        "400 pixels wide at the end edge"
    );
    // Focus moved in; Tab stays inside, on the header's close button.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "space");
    assert!(!open.get(), "the header's close button closes it");
    assert_eq!(*requests.borrow(), [false]);
    wait(cx, 100);
    let sliding = drawer_panel(cx).expect("it slides out before it goes");
    assert!(sliding.origin.x > 600.0, "partway out: {sliding:?}");
    wait(cx, 1000);
    assert_eq!(drawer_panel(cx), None, "gone once out");
    press(cx, "enter");
    assert_eq!(presses.get(), 2, "focus went back to the opener");
}

#[gpui::test]
fn a_drawer_without_a_scrim_leaves_the_page_usable(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        drawer(&open, &requests, &presses, |d| d.has_scrim(false)),
    );
    cx.simulate_resize(gpui_asterism::size(px(1000.0), px(600.0)));
    activate(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert!(open.get());
    wait(cx, 1000);
    // Focus stayed on the opener, and the page still takes clicks.
    press(cx, "enter");
    click(cx, 20.0, 16.0);
    assert_eq!(presses.get(), 3);
    assert!(open.get());
    // A click inside the panel stays there.
    click(cx, 990.0, 300.0);
    assert_eq!(presses.get(), 3);
    // Escape from the page closes it.
    press(cx, "escape");
    assert!(!open.get(), "Escape with focus on the page");
    assert_eq!(*requests.borrow(), [false]);
    // And from inside it.
    open.set(true);
    wait(cx, 1000);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "tab");
    // The focused close button's tooltip is the top layer: the first
    // Escape hides it.
    press(cx, "escape");
    assert!(open.get(), "Escape hides the close button's tooltip first");
    press(cx, "escape");
    assert!(!open.get(), "Escape with focus inside");
    assert_eq!(*requests.borrow(), [false, false]);
}

#[gpui::test]
fn a_required_drawer_without_a_scrim_takes_escape_without_closing(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        drawer(&open, &requests, &presses, |d| {
            d.has_scrim(false).purpose(DialogPurpose::Required)
        }),
    );
    activate(cx);
    press(cx, "escape");
    assert!(open.get());
    assert!(requests.borrow().is_empty());
}

#[gpui::test]
fn a_narrow_drawer_leaves_the_page_showing(cx: &mut TestAppContext) {
    for (width, full, expected) in [
        (None, false, 400.0),
        (Some(600.0), false, 444.0),
        (Some(600.0), true, 500.0),
    ] {
        let open = Rc::new(Cell::new(true));
        let requests = Rc::new(RefCell::new(Vec::new()));
        let presses = Rc::new(Cell::new(0));
        let cx = mount_in_root(
            cx,
            drawer(&open, &requests, &presses, move |d| {
                d.when_some(width, |d, w| d.width(px(w)))
                    .full_width_on_mobile(full)
            }),
        );
        cx.simulate_resize(gpui_asterism::size(px(500.0), px(600.0)));
        wait(cx, 1000);
        let panel = drawer_panel(cx).expect("the panel");
        assert_eq!(panel.size.width, expected, "{width:?}, full width {full}");
    }
}

#[gpui::test]
fn a_start_drawer_rests_on_the_start_edge(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        drawer(&open, &requests, &presses, |d| {
            d.side(gpui_asterism::DrawerSide::Start)
        }),
    );
    cx.simulate_resize(gpui_asterism::size(px(1000.0), px(600.0)));
    wait(cx, 1000);
    let panel = drawer_panel(cx).expect("the panel");
    assert_eq!((panel.origin.x, panel.size.width), (0.0, 400.0));
}

/// A shell, 300 pixels square, whose side navigation holds a "Home" item,
/// counted in `presses`, over a "More" group. Each change of its drawer goes
/// into `changes`.
fn shell(
    changes: &Rc<RefCell<Vec<bool>>>,
    presses: &Rc<Cell<usize>>,
    configure: impl Fn(AppShell) -> AppShell + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (changes, presses) = (changes.clone(), presses.clone());
    move || {
        let (changes, presses) = (changes.clone(), presses.clone());
        let shell = AppShell::new("shell")
            .side_nav(move |_, _| {
                let presses = presses.clone();
                SideNav::new("nav")
                    .child(
                        SideNavItem::new("home", "Home")
                            .on_click(move |_, _, _| presses.set(presses.get() + 1)),
                    )
                    .child(
                        SideNavItem::new("more", "More")
                            .collapsible(true)
                            .child(SideNavItem::new("archive", "Archive")),
                    )
            })
            .on_mobile_nav_open_change(move |open, _, _| changes.borrow_mut().push(*open));
        configure(shell).into_any_element()
    }
}

/// The middle of the shell's own toggle, at the end of its 48 pixel bar.
const SHELL_TOGGLE: (f32, f32) = (276.0, 24.0);

#[gpui::test]
fn a_narrow_shell_opens_its_navigation_in_a_drawer(cx: &mut TestAppContext) {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, shell(&changes, &presses, |shell| shell));
    cx.simulate_resize(gpui_asterism::size(px(768.0), px(600.0)));
    activate(cx);
    click(cx, SHELL_TOGGLE.0, SHELL_TOGGLE.1);
    assert!(changes.borrow().is_empty(), "no toggle at the breakpoint");

    cx.simulate_resize(gpui_asterism::size(px(500.0), px(600.0)));
    assert_eq!(drawer_panel(cx), None);
    click(cx, SHELL_TOGGLE.0, SHELL_TOGGLE.1);
    wait(cx, 1000);
    let panel = drawer_panel(cx).expect("the toggle opens the drawer");
    assert_eq!(
        (panel.origin.x, panel.size.width),
        (180.0, 320.0),
        "at the end edge, where the toggle is"
    );
    // Under the drawer's 49 pixel header: Home, then the group.
    click(cx, 300.0, 105.0);
    assert_eq!(*changes.borrow(), [true], "folding a group keeps it open");
    click(cx, 300.0, 72.0);
    assert_eq!(presses.get(), 1);
    assert_eq!(*changes.borrow(), [true, false], "an item closes it");
    wait(cx, 1000);
    assert_eq!(drawer_panel(cx), None);

    press(cx, "enter");
    wait(cx, 1000);
    assert!(drawer_panel(cx).is_some(), "focus went back to the toggle");
    press(cx, "escape");
    wait(cx, 1000);
    assert_eq!(drawer_panel(cx), None, "Escape closes it");
    assert_eq!(*changes.borrow(), [true, false, true, false]);
}

#[gpui::test]
fn a_controlled_shell_waits_for_its_owner(cx: &mut TestAppContext) {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        shell(&changes, &presses, |shell| shell.mobile_nav_open(false)),
    );
    cx.simulate_resize(gpui_asterism::size(px(500.0), px(600.0)));
    activate(cx);
    click(cx, SHELL_TOGGLE.0, SHELL_TOGGLE.1);
    wait(cx, 1000);
    assert_eq!(*changes.borrow(), [true]);
    assert_eq!(drawer_panel(cx), None);
}

#[gpui::test]
fn a_shell_drawer_opens_from_the_side_of_its_toggle(cx: &mut TestAppContext) {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        shell(&changes, &presses, |shell| {
            shell
                .has_mobile_nav_toggle(false)
                .mobile_nav(MobileNav::new("own").title("Menu").width(px(200.0)))
                .child(MobileNavToggle::new("toggle"))
        }),
    );
    cx.simulate_resize(gpui_asterism::size(px(500.0), px(600.0)));
    activate(cx);
    click(cx, 16.0, 16.0);
    wait(cx, 1000);
    let panel = drawer_panel(cx).expect("the shell opens the app's own drawer");
    assert_eq!((panel.origin.x, panel.size.width), (0.0, 200.0));
}

/// Whether a transparent box is outlined in the focus color from the left
/// edge of the window's content area, as the shell's content is.
fn content_ringed(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let outline = cx.tokens().focus.outline_color.hsla();
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .any(|q| q.border_color == outline && q.bounds.size.width.0 / scale >= 300.0)
    })
}

#[gpui::test]
fn a_shell_skips_to_its_content_and_scrolls_it_by_keyboard(cx: &mut TestAppContext) {
    let marker = gpui_asterism::red();
    let changes = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let height = Rc::new(Cell::new(2000.0));
    let cx = mount_in_root(cx, {
        let shell = {
            let height = height.clone();
            shell(&changes, &presses, move |shell| {
                shell.child(
                    div()
                        .h(px(height.get()))
                        .child(div().size(px(90.0)).bg(marker)),
                )
            })
        };
        move || {
            div()
                .w(px(1000.0))
                .h(px(300.0))
                .child(shell())
                .into_any_element()
        }
    });
    cx.simulate_resize(gpui_asterism::size(px(1000.0), px(600.0)));
    activate(cx);
    let skip = |cx: &mut VisualTestContext| {
        cx.update(|window, _| window.find_by_label("Skip to content").bounds())
    };
    assert_eq!(f32::from(skip(cx).size.width), 1.0, "hidden until focused");
    let navigation = cx.update(|window, _| window.find_all_by_role(Role::Navigation).remove(0));
    assert_eq!(navigation.label(), Some("Side navigation"));

    press(cx, "tab");
    let shown = skip(cx);
    assert_eq!(
        (f32::from(shown.left()), f32::from(shown.top())),
        (8.0, 8.0),
        "the first tab stop is the skip link"
    );
    assert!(f32::from(shown.size.width) > 60.0);
    press(cx, "enter");
    assert_eq!(f32::from(skip(cx).size.width), 1.0);
    assert!(!content_ringed(cx), "skipping draws no outline");
    press(cx, "down");
    assert_eq!(quad_top(cx, marker), Some(-40.0));
    press(cx, "home");
    assert_eq!(quad_top(cx, marker), Some(0.0));

    // Skip link, Home, More, Archive, then the content.
    press(cx, "tab");
    for _ in 0..4 {
        assert!(!content_ringed(cx));
        press(cx, "tab");
    }
    assert!(content_ringed(cx), "Tab outlines the content");
    press(cx, "end");
    assert_eq!(quad_top(cx, marker), None, "scrolled to the end");
    press(cx, "home");

    // Content that fits is no tab stop.
    height.set(100.0);
    cx.update(|window, _| window.refresh());
    click(cx, 20.0, 590.0);
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    for _ in 0..5 {
        press(cx, "tab");
        assert!(!content_ringed(cx));
    }
}

/// The top edge of the quad painted in exactly `color`.
fn quad_top(cx: &mut VisualTestContext, color: gpui_asterism::Hsla) -> Option<f32> {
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

#[gpui::test]
fn layout_content_scrolls_under_a_fixed_header(cx: &mut TestAppContext) {
    let (in_header, in_content) = (gpui_asterism::blue(), gpui_asterism::red());
    let cx = mount(cx, move || {
        Card::new()
            .h(px(160.0))
            .child(
                Layout::new()
                    .header(
                        LayoutHeader::new()
                            .has_divider(true)
                            .child(div().size(px(10.0)).bg(in_header)),
                    )
                    .content(
                        LayoutContent::new().child(
                            div()
                                .h(px(400.0))
                                .child(div().size(px(10.0)).bg(in_content)),
                        ),
                    ),
            )
            .into_any_element()
    });
    let header = quad_top(cx, in_header).expect("header painted");
    let content = quad_top(cx, in_content).expect("content painted");
    assert!(content > header);
    cx.simulate_event(ScrollEvent {
        position: point(px(100.0), px(120.0)),
        delta: ScrollDelta::Pixels(point(px(0.0), px(-10.0))),
        ..Default::default()
    });
    assert_eq!(quad_top(cx, in_header), Some(header), "the header stays");
    assert_eq!(
        quad_top(cx, in_content),
        Some(content - 10.0),
        "the content scrolls"
    );
}

/// Where the dialog's surface is painted, at whatever opacity: the last quad
/// in its color, since the dialog paints above the page.
fn dialog_surface(cx: &mut VisualTestContext) -> Option<(f32, f32)> {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let surface = cx.tokens().color.background_surface.hsla();
        let scale = window.scale_factor();
        window.rendered_scene().quads.iter().rev().find_map(|q| {
            let color = q.background.as_solid()?;
            let same = (color.h - surface.h).abs() < 1e-4
                && (color.s - surface.s).abs() < 1e-4
                && (color.l - surface.l).abs() < 1e-4;
            same.then(|| (q.bounds.origin.x.0 / scale, q.bounds.origin.y.0 / scale))
        })
    })
}

/// The dialog's surface a moment after it opens and once it settles.
fn dialog_entrance(cx: &mut VisualTestContext) -> ((f32, f32), (f32, f32)) {
    let medium_max = cx.update(|_, cx| cx.tokens().motion.duration.medium_max.as_millis() as u64);
    wait(cx, 10);
    let start = dialog_surface(cx).expect("open");
    wait(cx, medium_max);
    let end = dialog_surface(cx).expect("open");
    (start, end)
}

#[gpui::test]
fn a_dialog_slides_in_from_the_control_that_opened_it(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, dialog(&open, &requests, DialogPurpose::Info, false));
    activate(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert!(open.get());
    // The opener sits at the window's top-left corner, so the dialog comes
    // from up and left of its place, at most 16px away (`getDialogDirection`).
    let ((x0, y0), (x1, y1)) = dialog_entrance(cx);
    assert!(
        x0 < x1 && y0 < y1,
        "from the opener: ({x0}, {y0}) to ({x1}, {y1})"
    );
    assert!(((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt() <= 16.5);
}

#[gpui::test]
fn a_dialog_without_an_opener_rises_from_below(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, dialog(&open, &requests, DialogPurpose::Info, false));
    activate(cx);
    // Keyboard input with nothing focused: no control and no pointer opened it.
    press(cx, "escape");
    open.set(true);
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    let ((x0, y0), (x1, y1)) = dialog_entrance(cx);
    assert_eq!(x0, x1);
    assert!(y0 > y1 && y0 - y1 <= 16.5, "from below: {y0} to {y1}");
}

#[gpui::test]
fn a_positioned_dialog_rests_at_its_offsets(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        Dialog::new("dialog")
            .open(true)
            .width(px(200.0))
            .position(DialogPosition {
                top: Some(px(40.0)),
                end: Some(px(32.0)),
                ..DialogPosition::default()
            })
            .child(Text::new("Saved."))
            .into_any_element()
    });
    let (_, end) = dialog_entrance(cx);
    let width = cx.update(|window, _| f32::from(window.viewport_size().width));
    assert_eq!(end, (width - 32.0 - 200.0, 40.0));
}

#[gpui::test]
fn an_inline_dialog_draws_in_place_and_is_no_modal(cx: &mut TestAppContext) {
    let requests = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let requests = requests.clone();
        move || {
            let requests = requests.clone();
            div()
                .pt(px(50.0))
                .child(
                    Dialog::new("dialog")
                        .open(true)
                        .inline(true)
                        .on_open_change(move |open, _, _| requests.borrow_mut().push(*open))
                        .child(Text::new("A preview.")),
                )
                .into_any_element()
        }
    });
    activate(cx);
    // No entrance: it is in place on the first frame.
    assert_eq!(dialog_surface(cx), Some((0.0, 50.0)));
    let focused = cx.update(|window, cx| window.focused(cx).is_some());
    assert!(!focused, "it takes no focus");
    press(cx, "escape");
    click(cx, 600.0, 400.0);
    assert!(requests.borrow().is_empty(), "nothing dismisses it");
}

#[gpui::test]
fn a_dialog_opened_by_the_pointer_comes_from_it(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let open = open.clone();
        move || {
            let on_click = open.clone();
            div()
                .id("page")
                .size_full()
                .on_click(move |_, _, _| on_click.set(true))
                .child(
                    Dialog::new("dialog")
                        .open(open.get())
                        .child(Text::new("Saved.")),
                )
                .into_any_element()
        }
    });
    // The page is the window's top-left 300px, so a click at its far
    // corner is still up and left of the window's center.
    click(cx, 290.0, 290.0);
    assert!(open.get());
    let ((x0, y0), (x1, y1)) = dialog_entrance(cx);
    assert!(
        x0 < x1 && y0 < y1,
        "from the pointer: ({x0}, {y0}) to ({x1}, {y1})"
    );
    // Along the line from the pointer to the window's center (the start is
    // a frame into the entrance, and the offset is rounded to pixels).
    let viewport = cx.update(|window, _| window.viewport_size());
    let (dx, dy) = (
        f32::from(viewport.width) / 2.0 - 290.0,
        f32::from(viewport.height) / 2.0 - 290.0,
    );
    let (along, expected) = ((x1 - x0) / (y1 - y0), dx / dy);
    assert!(
        (along / expected - 1.0).abs() < 0.1,
        "along the line from the pointer to the center: {along} for {expected}"
    );
}
/// A dropdown menu logging each chosen row into `chosen` and each open
/// request into `opened`: Edit, Duplicate (disabled), Archive, Delete, a
/// checkbox row and two radio rows.
fn dropdown(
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
fn settle(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn press_settled(cx: &mut VisualTestContext, key: &str) {
    press(cx, key);
    settle(cx);
}

#[gpui::test]
fn dropdown_menu_moves_between_rows_by_keyboard(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, dropdown(&chosen, &opened));
    activate(cx);
    press(cx, "tab");
    // Down opens the menu on its first row; Enter chooses it and closes.
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*chosen.borrow(), ["Edit"]);
    assert_eq!(*opened.borrow(), [true, false]);
    // Focus went back to the button: Enter opens again on the first row.
    // Down reaches the disabled row, which Enter leaves alone.
    press_settled(cx, "enter");
    press_settled(cx, "down");
    assert_eq!(focused_node(cx).as_deref(), Some("Duplicate"));
    press_settled(cx, "enter");
    press_settled(cx, "space");
    assert_eq!(*chosen.borrow(), ["Edit"]);
    assert_eq!(opened.borrow().last(), Some(&true), "it stays open");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(chosen.borrow().last().unwrap(), "Archive");
    // Up opens on the last row; Down wraps around to the first.
    press_settled(cx, "up");
    press_settled(cx, "enter");
    assert_eq!(chosen.borrow().last().unwrap(), "view list");
    press_settled(cx, "up");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(chosen.borrow().last().unwrap(), "Edit");
    // End and Home jump; typing jumps to a row by its label.
    press_settled(cx, "down");
    press_settled(cx, "end");
    press_settled(cx, "home");
    press_settled(cx, "d");
    assert_eq!(focused_node(cx).as_deref(), Some("Duplicate"));
    press_settled(cx, "d");
    press_settled(cx, "enter");
    assert_eq!(chosen.borrow().last().unwrap(), "Delete");
}

/// How menus and popovers open, and where that leaves focus.
mod opening_a_menu {
    use super::*;

    /// What the focused control is called, empty for none.
    fn focused_label(cx: &mut VisualTestContext) -> String {
        focused_node(cx).unwrap_or_default()
    }

    #[gpui::test]
    fn a_key_held_as_a_menu_opens_picks_nothing(cx: &mut TestAppContext) {
        let chosen = Rc::new(RefCell::new(Vec::new()));
        let opened = Rc::new(RefCell::new(Vec::new()));
        let cx = mount_in_root(cx, dropdown(&chosen, &opened));
        activate(cx);
        press(cx, "tab");
        for key in ["enter", "space"] {
            let keystroke = Keystroke::parse(key).unwrap();
            for is_held in [false, true, true] {
                cx.simulate_event(KeyDownEvent {
                    keystroke: keystroke.clone(),
                    is_held,
                    prefer_character_input: false,
                });
                settle(cx);
            }
            cx.simulate_event(KeyUpEvent { keystroke });
            settle(cx);
            assert!(chosen.borrow().is_empty(), "{key}: {:?}", chosen.borrow());
            assert_eq!(opened.borrow().last(), Some(&true), "{key} opened it");
            press_settled(cx, "escape");
        }
    }

    #[gpui::test]
    fn tab_closes_a_menu_and_goes_on_from_its_button(cx: &mut TestAppContext) {
        let chosen = Rc::new(RefCell::new(Vec::new()));
        let opened = Rc::new(RefCell::new(Vec::new()));
        let menu = dropdown(&chosen, &opened);
        let cx = mount_in_root(cx, move || {
            div()
                .child(Button::new("before", "Before"))
                .child(menu())
                .child(Button::new("after", "After"))
                .into_any_element()
        });
        activate(cx);
        for (key, reached) in [("tab", "After"), ("shift-tab", "Before")] {
            while focused_label(cx) != "Actions" {
                press_settled(cx, "tab");
            }
            press_settled(cx, "down");
            assert_eq!(focused_label(cx), "Edit");
            press_settled(cx, key);
            assert_eq!(opened.borrow().last(), Some(&false), "{key} closes it");
            assert_eq!(focused_label(cx), reached);
        }
    }

    /// A controlled dropdown menu of Undo (disabled), Edit and Copy, after a
    /// button.
    fn controlled_dropdown(open: &Rc<Cell<bool>>) -> impl Fn() -> AnyElement + 'static {
        let open = open.clone();
        move || {
            let change = open.clone();
            div()
                .child(Button::new("page", "Page"))
                .child(
                    DropdownMenu::new("actions")
                        .button(Button::new("actions-button", "Actions"))
                        .open(open.get())
                        .on_open_change(move |next, _, _| change.set(*next))
                        .child(DropdownMenuItem::new("Undo").disabled(true))
                        .child(DropdownMenuItem::new("Edit"))
                        .child(DropdownMenuItem::new("Copy")),
                )
                .into_any_element()
        }
    }

    #[gpui::test]
    fn a_menu_opened_from_code_lands_on_its_first_enabled_row(cx: &mut TestAppContext) {
        let open = Rc::new(Cell::new(false));
        let cx = mount_in_root(cx, controlled_dropdown(&open));
        activate(cx);
        press_settled(cx, "tab");
        open.set(true);
        settle(cx);
        settle(cx);
        assert_eq!(focused_label(cx), "Edit");
        press_settled(cx, "escape");
        assert!(!open.get());
        assert_eq!(focused_label(cx), "Page", "focus goes back");
        // A press leaves focus on the menu, no row lit.
        let (x, y) = center_of(cx, "Actions");
        click(cx, x, y);
        settle(cx);
        assert!(open.get());
        let menus = nodes_with_role(cx, "Menu");
        assert_eq!(menus.len(), 1);
        assert_eq!(menus[0]["label"], "Actions");
        assert_eq!(nodes_with_role(cx, "MenuItem").len(), 3);
        let rows = ["Undo", "Edit", "Copy"];
        assert!(!rows.contains(&focused_label(cx).as_str()));
    }

    #[gpui::test]
    fn a_menu_drawn_open_takes_no_focus(cx: &mut TestAppContext) {
        let open = Rc::new(Cell::new(true));
        let cx = mount_in_root(cx, controlled_dropdown(&open));
        activate(cx);
        settle(cx);
        assert!(cx.update(|window, cx| window.focused(cx).is_none()));
        // Tab goes through the page as before; Down on the trigger goes in.
        press_settled(cx, "tab");
        assert_eq!(focused_label(cx), "Page");
        press_settled(cx, "tab");
        assert_eq!(focused_label(cx), "Actions");
        press_settled(cx, "down");
        assert_eq!(focused_label(cx), "Edit");
        press_settled(cx, "escape");
        assert!(!open.get());
        assert_eq!(focused_label(cx), "Actions", "focus goes back");
        // Opened again, it is opened from code.
        open.set(true);
        settle(cx);
        settle(cx);
        assert_eq!(focused_label(cx), "Edit");
    }

    #[gpui::test]
    fn escape_closes_a_menu_drawn_open_from_the_page(cx: &mut TestAppContext) {
        let open = Rc::new(Cell::new(true));
        let cx = mount_in_root(cx, controlled_dropdown(&open));
        activate(cx);
        press_settled(cx, "tab");
        press_settled(cx, "escape");
        assert!(!open.get());
        assert_eq!(focused_label(cx), "Page");
    }

    #[gpui::test]
    fn a_loading_trigger_opens_nothing(cx: &mut TestAppContext) {
        let opened = Rc::new(Cell::new(0));
        let cx = mount_in_root(cx, {
            let opened = opened.clone();
            move || {
                let on_open = |opened: &Rc<Cell<i32>>| {
                    let opened = opened.clone();
                    move |_: &bool, _: &mut Window, _: &mut gpui::App| opened.set(opened.get() + 1)
                };
                div()
                    .child(
                        DropdownMenu::new("menu")
                            .button(Button::new("menu-button", "Actions").loading(true))
                            .on_open_change(on_open(&opened))
                            .child(DropdownMenuItem::new("Edit")),
                    )
                    .child(
                        Popover::new("popover", Button::new("more", "More").loading(true))
                            .on_open_change(on_open(&opened))
                            .content("Details"),
                    )
                    .into_any_element()
            }
        });
        activate(cx);
        for label in ["Actions", "More"] {
            press_settled(cx, "tab");
            assert_eq!(focused_label(cx), label);
            for key in ["enter", "space", "down", "up"] {
                press_settled(cx, key);
            }
            let (x, y) = center_of(cx, label);
            click(cx, x, y);
            settle(cx);
            assert_eq!(opened.get(), 0, "{label}");
        }
    }

    #[gpui::test]
    fn page_keys_move_through_a_long_menu_by_what_it_shows(cx: &mut TestAppContext) {
        let cx = mount_in_root(cx, || {
            DropdownMenu::new("actions")
                .button(Button::new("actions-button", "Actions"))
                .menu_max_height(px(180.0))
                .children(
                    (0..30).map(|i| DropdownMenuItem::new(format!("Row {i}")).disabled(i == 0)),
                )
                .into_any_element()
        });
        activate(cx);
        let row = |cx: &mut VisualTestContext| -> usize { focused_label(cx)[4..].parse().unwrap() };
        press(cx, "tab");
        press_settled(cx, "down");
        assert_eq!(row(cx), 1);
        // To the last row shown, then a view further each time, never around.
        press_settled(cx, "pagedown");
        let first = row(cx);
        assert!((3..8).contains(&first), "{first}");
        press_settled(cx, "pagedown");
        let second = row(cx);
        assert!((first + 2..=first + 6).contains(&second), "{second}");
        for _ in 0..12 {
            press_settled(cx, "pagedown");
        }
        assert_eq!(row(cx), 29);
        // Back to the first row shown, then on to the first of all, a disabled
        // one.
        press_settled(cx, "pageup");
        let back = row(cx);
        assert!((23..28).contains(&back), "{back}");
        for _ in 0..12 {
            press_settled(cx, "pageup");
        }
        assert_eq!(row(cx), 0);
    }
}

#[gpui::test]
fn dropdown_menu_closes_on_escape_and_tab_and_keeps_toggles_open(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, dropdown(&chosen, &opened));
    activate(cx);
    press(cx, "tab");
    press_settled(cx, "down");
    press_settled(cx, "escape");
    assert_eq!(*opened.borrow(), [true, false], "Escape closes it");
    press_settled(cx, "down");
    press_settled(cx, "tab");
    assert_eq!(
        *opened.borrow(),
        [true, false, true, false],
        "Tab closes it"
    );
    assert!(chosen.borrow().is_empty());
    // A checkbox row toggles and leaves the menu open.
    press_settled(cx, "down");
    press_settled(cx, "o");
    press_settled(cx, "space");
    assert_eq!(*chosen.borrow(), ["owner true"]);
    assert_eq!(
        opened.borrow().last(),
        Some(&true),
        "a toggle keeps it open"
    );
    press_settled(cx, "escape");
    assert_eq!(opened.borrow().last(), Some(&false));
}

#[gpui::test]
fn dropdown_menu_rows_follow_the_pointer(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, dropdown(&chosen, &opened));
    click(cx, 10.0, 10.0);
    settle(cx);
    assert_eq!(*opened.borrow(), [true], "a click on the button opens it");
    // Wait out the entrance, which slides the menu into place.
    wait(cx, 500);
    settle(cx);
    let (first, second) = cx.update(|_, cx| {
        let t = cx.tokens();
        // The button, the gap, the menu's padding, then 32px rows 2px apart.
        let top = t.size.element_md + t.space.s1 + t.space.s1;
        let row = t.space.s1_5 * 2.0 + t.text.body.size * t.text.body.leading;
        (
            top + row / 2.0,
            top + row + t.space.s0_5 + row * 1.5 + t.space.s0_5,
        )
    });
    // The disabled second row takes no click.
    click(cx, 30.0, (first + second) / 2.0 + 1.0);
    settle(cx);
    assert!(chosen.borrow().is_empty(), "{:?}", chosen.borrow());
    click(cx, 30.0, first);
    settle(cx);
    assert_eq!(*chosen.borrow(), ["Edit"]);
    assert_eq!(*opened.borrow(), [true, false], "choosing a row closes it");
}

type At = gpui::Point<gpui::Pixels>;

/// Moves the pointer over the control labeled `label` with `button` held.
fn slide_to(cx: &mut VisualTestContext, label: &str, button: MouseButton) -> At {
    let (x, y) = center_of(cx, label);
    let at = point(px(x), px(y));
    cx.simulate_mouse_move(at, Some(button), Modifiers::default());
    settle(cx);
    settle(cx);
    at
}

/// Presses `button` at `at` and waits out the entrance of what it opens.
fn hold(cx: &mut VisualTestContext, at: At, button: MouseButton) {
    cx.simulate_mouse_down(at, button, Modifiers::default());
    settle(cx);
    wait(cx, 500);
    settle(cx);
}

fn let_go(cx: &mut VisualTestContext, at: At, button: MouseButton) {
    cx.simulate_mouse_up(at, button, Modifiers::default());
    settle(cx);
}

#[gpui::test]
fn a_press_on_a_menu_picks_the_row_it_is_let_go_on(cx: &mut TestAppContext) {
    let left = MouseButton::Left;
    let trigger = point(px(10.0), px(10.0));
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let menu = dropdown(&chosen, &opened);
        // A narrow trigger, leaving room beside its menu.
        move || div().w(px(120.0)).child(menu()).into_any_element()
    });
    activate(cx);

    hold(cx, trigger, left);
    let at = slide_to(cx, "Archive", left);
    let_go(cx, at, left);
    assert_eq!(*chosen.borrow(), ["Archive"]);
    assert_eq!(*opened.borrow(), [true, false]);

    // A disabled row takes nothing and leaves the menu open, for a click.
    hold(cx, trigger, left);
    let at = slide_to(cx, "Duplicate", left);
    let_go(cx, at, left);
    assert_eq!(chosen.borrow().len(), 1);
    assert_eq!(opened.borrow().len(), 3);
    click_label(cx, "Edit");
    settle(cx);
    assert_eq!(*chosen.borrow(), ["Archive", "Edit"], "once");

    // Back on the trigger the menu stays; outside, it closes.
    hold(cx, trigger, left);
    slide_to(cx, "Archive", left);
    let_go(cx, trigger, left);
    assert_eq!(opened.borrow().last(), Some(&true));
    press_settled(cx, "escape");
    hold(cx, trigger, left);
    slide_to(cx, "Archive", left);
    let_go(cx, point(px(280.0), px(10.0)), left);
    assert_eq!(opened.borrow().last(), Some(&false));
    assert_eq!(*chosen.borrow(), ["Archive", "Edit"]);
}

#[gpui::test]
fn a_right_press_picks_the_context_menu_row_it_is_let_go_on(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, context_menu(&chosen, &opened, false));
    activate(cx);
    hold(cx, point(px(120.0), px(60.0)), MouseButton::Right);
    let at = slide_to(cx, "Delete", MouseButton::Right);
    let_go(cx, at, MouseButton::Right);
    assert_eq!(*chosen.borrow(), ["Delete"]);
    assert_eq!(*opened.borrow(), [true, false]);
}

/// A context menu filling the harness, holding a button, logging each
/// chosen row into `chosen` and each open change into `opened`; with
/// `disabled`, right-clicks on it reach the harness, logged as "page".
fn context_menu(
    chosen: &Rc<RefCell<Vec<String>>>,
    opened: &Rc<RefCell<Vec<bool>>>,
    disabled: bool,
) -> impl Fn() -> AnyElement + 'static {
    let (chosen, opened) = (chosen.clone(), opened.clone());
    move || {
        let item = |label: &'static str| {
            let chosen = chosen.clone();
            ContextMenuItem::new(label)
                .on_click(move |_, _, _| chosen.borrow_mut().push(label.into()))
        };
        let (opened, page, inside) = (opened.clone(), chosen.clone(), chosen.clone());
        div()
            .id("page")
            .size_full()
            .on_mouse_down(MouseButton::Right, move |_, _, _| {
                page.borrow_mut().push("page".into())
            })
            .child(
                ContextMenu::new("file")
                    .size_full()
                    .disabled(disabled)
                    .on_open_change(move |open, _, _| opened.borrow_mut().push(*open))
                    .item(item("Rename"))
                    .item(item("Delete"))
                    .child(
                        Button::new("file-button", "report.pdf")
                            .on_click(move |_, _, _| inside.borrow_mut().push("button".into())),
                    ),
            )
            .into_any_element()
    }
}

fn right_click(cx: &mut VisualTestContext, x: f32, y: f32) {
    let at = point(px(x), px(y));
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    settle(cx);
    // Wait out the entrance, which slides the menu into place.
    wait(cx, 500);
    settle(cx);
}

/// The open menu's surface: the widest quad painted in the popover color.
fn menu_surface(cx: &mut VisualTestContext) -> Option<gpui_asterism::Bounds<f32>> {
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

#[gpui::test]
fn a_context_menu_opens_at_the_pointer_on_its_first_row(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, context_menu(&chosen, &opened, false));
    activate(cx);
    assert!(menu_surface(cx).is_none());
    right_click(cx, 120.0, 60.0);
    assert_eq!(*opened.borrow(), [true]);
    let menu = menu_surface(cx).expect("a right-click opens the menu");
    // Below and after the 1px anchor at the pointer.
    assert_eq!((menu.origin.x, menu.origin.y), (120.0, 61.0), "{menu:?}");
    assert_eq!(menu.size.width, 160.0, "the least width");
    // The first row has focus: Enter chooses it and closes the menu.
    press_settled(cx, "enter");
    assert_eq!(*chosen.borrow(), ["Rename"]);
    assert_eq!(*opened.borrow(), [true, false]);
    assert!(menu_surface(cx).is_none());
    // A right-click while open opens it anew at the new pointer.
    right_click(cx, 20.0, 20.0);
    right_click(cx, 60.0, 100.0);
    let menu = menu_surface(cx).expect("open again");
    assert_eq!((menu.origin.x, menu.origin.y), (60.0, 101.0), "{menu:?}");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(chosen.borrow().last().unwrap(), "Delete");
    assert_eq!(opened.borrow().last(), Some(&false));
    assert!(
        !chosen.borrow().iter().any(|c| c == "page"),
        "the menu takes the right-clicks"
    );
}

#[gpui::test]
fn a_context_menu_closes_on_escape_or_a_click_outside(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, context_menu(&chosen, &opened, false));
    activate(cx);
    right_click(cx, 120.0, 60.0);
    press_settled(cx, "escape");
    assert_eq!(*opened.borrow(), [true, false], "Escape closes it");
    assert!(menu_surface(cx).is_none());
    right_click(cx, 120.0, 60.0);
    click(cx, 20.0, 250.0);
    settle(cx);
    assert_eq!(
        *opened.borrow(),
        [true, false, true, false],
        "so does a click outside"
    );
    assert!(menu_surface(cx).is_none());
    assert!(chosen.borrow().is_empty(), "{:?}", chosen.borrow());
}

#[gpui::test]
fn shift_f10_opens_a_context_menu_below_its_trigger_and_escape_gives_focus_back(
    cx: &mut TestAppContext,
) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, context_menu(&chosen, &opened, false));
    activate(cx);
    press(cx, "tab");
    let button = cx
        .update(|window, cx| window.focused(cx))
        .expect("the button has focus");
    press_settled(cx, "shift-f10");
    wait(cx, 500);
    settle(cx);
    assert_eq!(*opened.borrow(), [true]);
    let menu = menu_surface(cx).expect("Shift-F10 opens the menu");
    // At the bottom-start corner of the trigger, which fills the 300px
    // harness: the anchor steps back into the trigger's last pixel row, and
    // the menu keeps the layer's gutter from the window's left edge.
    let gutter = cx.update(|_, cx| cx.tokens().space.s4);
    assert_eq!((menu.origin.x, menu.origin.y), (gutter, 300.0), "{menu:?}");
    press_settled(cx, "escape");
    assert_eq!(*opened.borrow(), [true, false]);
    assert_eq!(
        cx.update(|window, cx| window.focused(cx)),
        Some(button),
        "focus goes back"
    );
    press(cx, "menu");
    settle(cx);
    assert_eq!(
        *opened.borrow(),
        [true, false, true],
        "the Menu key opens it too"
    );
}

#[gpui::test]
fn a_disabled_context_menu_leaves_right_clicks_alone(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, context_menu(&chosen, &opened, true));
    activate(cx);
    right_click(cx, 120.0, 60.0);
    assert!(opened.borrow().is_empty());
    assert!(menu_surface(cx).is_none());
    assert_eq!(
        *chosen.borrow(),
        ["page"],
        "the right-click reaches the page"
    );
    press(cx, "tab");
    press_settled(cx, "shift-f10");
    assert!(opened.borrow().is_empty(), "nor does Shift-F10 open it");
}

fn clipboard(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

/// Each kind of field, by its label.
fn fields_with_text(value: &Rc<RefCell<SharedString>>) -> Vec<(&'static str, AnyElement)> {
    let people = || vec![SearchableItem::new("ada", "Ada")];
    let text = value.borrow().clone();
    let keep = || {
        let value = value.clone();
        move |next: &SharedString, _: &mut Window, _: &mut gpui_asterism::App| {
            *value.borrow_mut() = next.clone();
        }
    };
    vec![
        (
            "text",
            TextInput::new("a", "Name")
                .value(text.clone())
                .on_change(keep())
                .into_any_element(),
        ),
        ("number", NumberInput::new("b", "Count").into_any_element()),
        (
            "area",
            TextArea::new("c", "Notes")
                .value(text)
                .on_change(keep())
                .into_any_element(),
        ),
        ("date", DateInput::new("d", "Day").into_any_element()),
        ("time", TimeInput::new("e", "Time").into_any_element()),
        ("both", DateTimeInput::new("f", "Start").into_any_element()),
        (
            "composer",
            gpui_asterism::ChatComposerInput::new("g").into_any_element(),
        ),
        (
            "typeahead",
            Typeahead::new("h", "Person", people()).into_any_element(),
        ),
        (
            "tokenizer",
            Tokenizer::new("i", "People", people()).into_any_element(),
        ),
    ]
}

#[gpui::test]
fn every_field_has_a_menu_for_its_text(cx: &mut TestAppContext) {
    let shown = Rc::new(Cell::new(0));
    let value = Rc::new(RefCell::new(SharedString::default()));
    let names = fields_with_text(&value).into_iter().map(|field| field.0);
    let cx = mount_in_root(cx, {
        let (shown, value) = (shown.clone(), value.clone());
        move || {
            div()
                .w(px(280.0))
                .child(fields_with_text(&value).swap_remove(shown.get()).1)
                .into_any_element()
        }
    });
    activate(cx);
    for (index, name) in names.enumerate() {
        shown.set(index);
        *value.borrow_mut() = SharedString::default();
        cx.update(|window, cx| {
            window.blur(cx);
            cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
            window.refresh();
        });
        settle(cx);
        press_settled(cx, "tab");
        if focused_of(cx, Role::Button).is_some() {
            // The calendar's button comes before the text.
            press_settled(cx, "tab");
        }
        type_text(cx, "12");
        press_settled(cx, "shift-f10");
        wait(cx, 500);
        settle(cx);
        // With nothing selected, Cut and Copy are off.
        let rows = nodes_with_role(cx, "MenuItem");
        assert_eq!(rows.len(), 4, "{name}: {rows:?}");
        press_settled(cx, "end");
        press_settled(cx, "enter");
        press_settled(cx, "shift-f10");
        wait(cx, 500);
        settle(cx);
        press_settled(cx, "home");
        press_settled(cx, "enter");
        assert_eq!(clipboard(cx).as_deref(), Some("12"), "{name}: cut");
        type_text(cx, "3");
        press_settled(cx, "secondary-a");
        press_settled(cx, "secondary-c");
        assert_eq!(clipboard(cx).as_deref(), Some("3"), "{name}: focus is back");
    }
}

/// As in a browser, a right-click on a field that does not have focus gives
/// it to the field, where Escape leaves it.
#[gpui::test]
fn a_right_click_on_a_field_gives_it_focus(cx: &mut TestAppContext) {
    let shown = Rc::new(Cell::new(0));
    let value = Rc::new(RefCell::new(SharedString::default()));
    let names = fields_with_text(&value).into_iter().map(|field| field.0);
    let cx = mount_in_root(cx, {
        let (shown, value) = (shown.clone(), value.clone());
        move || {
            div()
                .w(px(280.0))
                .child(fields_with_text(&value).swap_remove(shown.get()).1)
                .into_any_element()
        }
    });
    activate(cx);
    for (index, name) in names.enumerate() {
        shown.set(index);
        *value.borrow_mut() = SharedString::default();
        cx.update(|window, cx| {
            window.blur(cx);
            cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
            window.refresh();
        });
        settle(cx);
        // The composer has no label above its text.
        right_click(cx, 60.0, if name == "composer" { 20.0 } else { 40.0 });
        let rows = nodes_with_role(cx, "MenuItem");
        assert_eq!(rows.len(), 4, "{name}: {rows:?}");
        // The key that opens the menu does nothing in it.
        press_settled(cx, "shift-f10");
        press_settled(cx, "escape");
        type_text(cx, "7");
        press_settled(cx, "secondary-a");
        press_settled(cx, "secondary-c");
        assert_eq!(clipboard(cx).as_deref(), Some("7"), "{name}");
    }
}

#[gpui::test]
fn the_menu_of_a_fields_text_is_no_blur(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(
        cx,
        number_input(&value, &reported, {
            let log = log.clone();
            move |input| {
                let (focus, blur) = (log.clone(), log.clone());
                input
                    .on_focus(move |_, _, _| focus.borrow_mut().push("focus"))
                    .on_blur(move |_, _, _| blur.borrow_mut().push("blur"))
            }
        }),
    );
    activate(cx);
    press_settled(cx, "tab");
    type_text(cx, "12");
    right_click(cx, FIELD.0, FIELD.1);
    assert_eq!(nodes_with_role(cx, "MenuItem").len(), 4);
    press_settled(cx, "escape");
    assert!(nodes_with_role(cx, "MenuItem").is_empty());
    assert_eq!(*log.borrow(), ["focus"]);
    assert!(reported.borrow().is_empty(), "the draft stays one");

    right_click(cx, FIELD.0, FIELD.1);
    cx.update(|window, cx| window.blur(cx));
    settle(cx);
    settle(cx);
    assert_eq!(*log.borrow(), ["focus", "blur"], "leaving from the menu");
    assert_eq!(*reported.borrow(), [Some(12.0)]);
}

/// Right-clicked while its calendar is open, a field shows the menu over the
/// calendar, which stays.
#[gpui::test]
fn the_menu_of_a_fields_text_is_over_its_popup(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || DateInput::new("day", "Day").into_any_element());
    activate(cx);
    click(cx, 60.0, FIELD.1);
    settle(cx);
    wait(cx, 500);
    settle(cx);
    let days = |cx: &mut VisualTestContext| nodes_with_role(cx, "GridCell").len();
    let shown = days(cx);
    assert!(shown > 0, "a click opens the calendar");
    right_click(cx, 60.0, FIELD.1);
    let (x, y) = center_of_label(cx, "Paste");
    hover(cx, x, y);
    click(cx, x, y);
    settle(cx);
    wait(cx, 500);
    settle(cx);
    assert!(
        nodes_with_role(cx, "MenuItem").is_empty(),
        "the click chose the row, not the day under it"
    );
    assert_eq!(days(cx), shown, "the calendar stays");
}

#[gpui::test]
fn a_masked_or_disabled_field_does_not_give_its_text_away(cx: &mut TestAppContext) {
    let disabled = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let disabled = disabled.clone();
        move || {
            TextInput::new("secret", "Password")
                .value("hunter2")
                .masked(true)
                .disabled(disabled.get())
                .width(px(240.0))
                .into_any_element()
        }
    });
    activate(cx);
    press_settled(cx, "tab");
    right_click(cx, FIELD.0, FIELD.1);
    press_settled(cx, "home");
    press_settled(cx, "enter");
    let copied = clipboard(cx);
    assert_ne!(copied.as_deref(), Some("hunter2"));
    disabled.set(true);
    cx.update(|window, cx| {
        window.blur(cx);
        window.refresh();
    });
    settle(cx);
    wait(cx, 500);
    right_click(cx, FIELD.0, FIELD.1);
    assert!(menu_surface(cx).is_none(), "a disabled field has no menu");
}
/// A menu of Edit, Share (a sub-menu of Email and Link) and Delete, logging
/// chosen rows into `log`, the menu's open requests into `opened` and the
/// sub-menu's into `sub`.
fn submenu_dropdown(
    log: &Rc<RefCell<Vec<String>>>,
    opened: &Rc<RefCell<Vec<bool>>>,
    sub: &Rc<RefCell<Vec<bool>>>,
    presentation: DropdownMenuSubMenuPresentation,
) -> impl Fn() -> AnyElement + 'static {
    let (log, opened, sub) = (log.clone(), opened.clone(), sub.clone());
    move || {
        let item = |label: &'static str| {
            let log = log.clone();
            DropdownMenuItem::new(label)
                .on_click(move |_, _, _| log.borrow_mut().push(label.into()))
        };
        let (opened, sub) = (opened.clone(), sub.clone());
        DropdownMenu::new("actions")
            .button(Button::new("actions-button", "Actions"))
            .on_open_change(move |open, _, _| opened.borrow_mut().push(*open))
            .child(item("Edit"))
            .child(
                DropdownMenuSubMenu::new("Share")
                    .presentation(presentation)
                    .delay(std::time::Duration::ZERO)
                    .on_open_change(move |open, _, _| sub.borrow_mut().push(*open))
                    .child(item("Email"))
                    .child(item("Link")),
            )
            .child(item("Delete"))
            .into_any_element()
    }
}

#[gpui::test]
fn a_submenu_flies_out_by_keyboard(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let sub = Rc::new(RefCell::new(Vec::new()));
    let flyout = DropdownMenuSubMenuPresentation::Flyout;
    let cx = mount_in_root(cx, submenu_dropdown(&log, &opened, &sub, flyout));
    activate(cx);
    press(cx, "tab");
    // Right on the sub-menu's row opens it on its first row; choosing a row
    // in it closes the whole menu.
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "right");
    assert_eq!(*sub.borrow(), [true]);
    press_settled(cx, "enter");
    assert_eq!(*log.borrow(), ["Email"]);
    assert_eq!(*opened.borrow(), [true, false]);
    assert_eq!(*sub.borrow(), [true, false]);
    // Enter opens it too; Left closes it alone, back on its row.
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    press_settled(cx, "down");
    press_settled(cx, "left");
    assert_eq!(*sub.borrow(), [true, false, true, false]);
    assert_eq!(opened.borrow().last(), Some(&true));
    press_settled(cx, "enter");
    assert_eq!(*log.borrow(), ["Email"], "Enter on the row opened it again");
    // Escape closes the flyout alone; typing picks a row in the flyout.
    press_settled(cx, "escape");
    assert_eq!(opened.borrow().last(), Some(&true));
    press_settled(cx, "right");
    press_settled(cx, "l");
    press_settled(cx, "enter");
    assert_eq!(*log.borrow(), ["Email", "Link"]);
    assert_eq!(opened.borrow().last(), Some(&false));
    // Tab in a flyout closes every level.
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "right");
    press_settled(cx, "tab");
    assert_eq!(opened.borrow().last(), Some(&false));
    assert_eq!(sub.borrow().last(), Some(&false));
}

#[gpui::test]
fn right_to_left_a_submenu_opens_with_left_and_closes_with_right(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let sub = Rc::new(RefCell::new(Vec::new()));
    let flyout = DropdownMenuSubMenuPresentation::Flyout;
    let cx = mount_in_root(cx, submenu_dropdown(&log, &opened, &sub, flyout));
    cx.update(|_, cx| gpui_asterism::base::LayoutDirection::Rtl.set_global(cx));
    settle(cx);
    activate(cx);
    press(cx, "tab");
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "right");
    assert_eq!(*sub.borrow(), [] as [bool; 0], "right leads nowhere");
    press_settled(cx, "left");
    assert_eq!(*sub.borrow(), [true]);
    press_settled(cx, "right");
    assert_eq!(*sub.borrow(), [true, false]);
    assert_eq!(*opened.borrow(), [true], "the menu itself stays open");
}

#[gpui::test]
fn a_drill_in_submenu_replaces_the_rows(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let sub = Rc::new(RefCell::new(Vec::new()));
    let drill = DropdownMenuSubMenuPresentation::DrillIn;
    let cx = mount_in_root(cx, submenu_dropdown(&log, &opened, &sub, drill));
    activate(cx);
    press(cx, "tab");
    // The view lands on its first row after Back.
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "right");
    assert_eq!(*sub.borrow(), [true]);
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*log.borrow(), ["Link"]);
    assert_eq!(*opened.borrow(), [true, false]);
    assert_eq!(*sub.borrow(), [true, false]);
    // Left goes back to the row it came from.
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    press_settled(cx, "left");
    assert_eq!(*sub.borrow(), [true, false, true, false]);
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*log.borrow(), ["Link", "Delete"]);
    // The Back row and Escape go back too.
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "right");
    press_settled(cx, "up");
    press_settled(cx, "enter");
    assert_eq!(sub.borrow().last(), Some(&false));
    assert_eq!(opened.borrow().last(), Some(&true));
    press_settled(cx, "enter");
    press_settled(cx, "escape");
    assert_eq!(opened.borrow().last(), Some(&true), "Escape left the view");
    press_settled(cx, "escape");
    assert_eq!(opened.borrow().last(), Some(&false));
}

#[gpui::test]
fn a_submenu_opens_on_hover_and_closes_when_the_pointer_leaves(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let sub = Rc::new(RefCell::new(Vec::new()));
    let flyout = DropdownMenuSubMenuPresentation::Flyout;
    let cx = mount(cx, submenu_dropdown(&log, &opened, &sub, flyout));
    click(cx, 10.0, 10.0);
    settle(cx);
    wait(cx, 500);
    settle(cx);
    let (first, second) = cx.update(|_, cx| {
        let t = cx.tokens();
        let top = t.size.element_md + t.space.s1 + t.space.s1;
        let row = t.space.s1_5 * 2.0 + t.text.body.size * t.text.body.leading;
        (top + row / 2.0, top + row + t.space.s0_5 + row / 2.0)
    });
    hover(cx, 30.0, second);
    settle(cx);
    assert_eq!(*sub.borrow(), [true], "hovering its row opens it");
    // A pointer that stops where it left the row may still be heading for
    // the flyout; its next move, away from it, lets the delay run out.
    hover(cx, 30.0, first);
    wait(cx, 300);
    settle(cx);
    assert_eq!(*sub.borrow(), [true], "still on its way to the flyout");
    hover(cx, 20.0, first);
    wait(cx, 300);
    settle(cx);
    assert_eq!(
        *sub.borrow(),
        [true, false],
        "leaving for another row closes it"
    );
    // Right after a close the row ignores the pointer, until it leaves.
    hover(cx, 30.0, second);
    settle(cx);
    assert_eq!(*sub.borrow(), [true, false], "the reopen guard holds");
    hover(cx, 30.0, first);
    hover(cx, 30.0, second);
    settle(cx);
    assert_eq!(*sub.borrow(), [true, false, true]);
    // The click that follows a hover-open pins the flyout.
    click(cx, 30.0, second);
    settle(cx);
    hover(cx, 30.0, first);
    hover(cx, 20.0, first);
    wait(cx, 300);
    settle(cx);
    assert_eq!(*sub.borrow(), [true, false, true], "a click pins it");
    assert!(log.borrow().is_empty());
    assert_eq!(*opened.borrow(), [true]);
}

#[gpui::test]
fn a_dropdown_menu_reports_trigger_clicks_and_tabs_through_its_regions(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (log, clicks) = (log.clone(), clicks.clone());
        move || {
            let button = |label: &'static str| {
                let log = log.clone();
                Button::new(label, label).on_click(move |_, _, _| log.borrow_mut().push(label))
            };
            let clicks = clicks.clone();
            DropdownMenu::new("actions")
                .button(Button::new("actions-button", "Actions"))
                .on_click(move |opens, _, _| clicks.borrow_mut().push(*opens))
                .header(button("header"))
                .footer(button("footer"))
                .child(DropdownMenuItem::new("Edit"))
                .into_any_element()
        }
    });
    activate(cx);
    press(cx, "tab");
    press_settled(cx, "enter");
    assert_eq!(*clicks.borrow(), [true], "Enter on the trigger");
    // Tab walks the header, the menu and the footer, wrapping around.
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert_eq!(*log.borrow(), ["footer"]);
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert_eq!(*log.borrow(), ["footer", "header"]);
    press_settled(cx, "escape");
    assert_eq!(*clicks.borrow(), [true], "a dismissal is no trigger click");
    click(cx, 10.0, 10.0);
    settle(cx);
    assert_eq!(*clicks.borrow(), [true, true], "a press that opens it");
    click(cx, 10.0, 10.0);
    settle(cx);
    assert_eq!(*clicks.borrow(), [true, true, false], "one that closes it");
}

#[gpui::test]
fn selector_opens_navigates_and_picks_by_keyboard(cx: &mut TestAppContext) {
    let value: Rc<RefCell<Option<SharedString>>> = Rc::new(RefCell::new(Some("apple".into())));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (value, opened) = (value.clone(), opened.clone());
        move || {
            let (on_pick, on_clear, on_open) = (value.clone(), value.clone(), opened.clone());
            Selector::new("fruit", "Fruit")
                .width(px(220.0))
                .when_some(value.borrow().clone(), Selector::value)
                .has_clear(true)
                .options([
                    SelectorEntry::Option(SelectorOption::new("apple", "Apple")),
                    SelectorEntry::Option(SelectorOption::new("pear", "Pear").disabled(true)),
                    SelectorEntry::Option(SelectorOption::new("banana", "Banana")),
                    SelectorEntry::Option(SelectorOption::new("orange", "Orange")),
                ])
                .on_change(move |next, _, _| *on_pick.borrow_mut() = Some(next.clone()))
                .on_clear(move |_, _, _| *on_clear.borrow_mut() = None)
                .on_open_change(move |open, _, _| on_open.borrow_mut().push(*open))
                .into_any_element()
        }
    });
    activate(cx);
    press(cx, "tab");
    // Down opens on the selected option (Apple); another Down skips disabled Pear to Banana.
    press_settled(cx, "down");
    assert_eq!(*opened.borrow(), [true]);
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(value.borrow().as_deref(), Some("banana"));
    assert_eq!(*opened.borrow(), [true, false]);

    // Escape closes without changing the selection.
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "escape");
    assert_eq!(value.borrow().as_deref(), Some("banana"));
    assert_eq!(opened.borrow().last(), Some(&false));

    // Typeahead on a closed trigger picks directly.
    press_settled(cx, "o");
    assert_eq!(value.borrow().as_deref(), Some("orange"));

    // Backspace on a closed clearable trigger clears the value.
    press_settled(cx, "backspace");
    assert_eq!(*value.borrow(), None);

    // Up on an empty selection opens on the last enabled option (Orange).
    press_settled(cx, "up");
    press_settled(cx, "enter");
    assert_eq!(value.borrow().as_deref(), Some("orange"));
}

#[gpui::test]
fn selectors_draw_options_with_content_of_your_own(cx: &mut TestAppContext) {
    let value: Rc<RefCell<SharedString>> = Rc::new(RefCell::new("apple".into()));
    let width = |option: &SelectorOption| match option.value().as_ref() {
        "apple" => 41.0,
        _ => 42.0,
    };
    let cx = mount_in_root(cx, {
        let value = value.clone();
        move || {
            let on_pick = value.clone();
            let options = || {
                [
                    SelectorOption::new("apple", "Apple"),
                    SelectorOption::new("pear", "Pear").disabled(true),
                    SelectorOption::new("banana", "Banana"),
                ]
            };
            div()
                .child(
                    Selector::new("fruit", "Fruit")
                        .width(px(220.0))
                        .value(value.borrow().clone())
                        .options(options())
                        .render_option(move |option, _, _| marker(width(option)))
                        .render_value(move |option, _, _| marker(width(option) + 10.0))
                        .on_change(move |next, _, _| *on_pick.borrow_mut() = next.clone()),
                )
                .child(
                    MultiSelector::new("basket", "Basket")
                        .width(px(220.0))
                        .value(["apple"])
                        .options(options())
                        .render_option(move |option, _, _| marker(width(option) + 20.0)),
                )
                .into_any_element()
        }
    });
    activate(cx);
    assert!(shows_block(cx, 51.0), "the trigger draws the selected one");
    assert!(!shows_block(cx, 41.0), "the list is closed");
    press(cx, "tab");
    press_settled(cx, "down");
    settle(cx);
    wait(cx, 500);
    assert!(shows_block(cx, 41.0) && shows_block(cx, 42.0));
    // Rows keep the option's name and state for screen readers and letters.
    let row = |cx: &mut VisualTestContext, label: &str| {
        let rows = nodes_with_role(cx, "ListBoxOption");
        let row = rows.iter().find(|row| row["label"] == label).unwrap();
        row["selected"].as_bool()
    };
    assert_eq!(row(cx, "Apple"), Some(true));
    assert_eq!(row(cx, "Banana"), Some(false));
    assert!(written_node(cx, "Pear").is_disabled());
    press_settled(cx, "b");
    press_settled(cx, "enter");
    assert_eq!(value.borrow().as_ref(), "banana");
    assert!(shows_block(cx, 52.0) && !shows_block(cx, 51.0));

    press_settled(cx, "tab");
    press_settled(cx, "down");
    settle(cx);
    wait(cx, 500);
    assert!(shows_block(cx, 61.0) && shows_block(cx, 62.0));
}

#[gpui::test]
fn selector_search_filters_and_disabled_or_readonly_stay_closed(cx: &mut TestAppContext) {
    let value: Rc<RefCell<Option<SharedString>>> = Rc::new(RefCell::new(None));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (value, opened) = (value.clone(), opened.clone());
        move || {
            let (on_pick, on_open) = (value.clone(), opened.clone());
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    Selector::new("searchable", "Fruit")
                        .width(px(260.0))
                        .has_search(true)
                        .when_some(value.borrow().clone(), Selector::value)
                        .options(["Apple", "Banana", "Blueberry", "Cherry"])
                        .on_change(move |next, _, _| *on_pick.borrow_mut() = Some(next.clone()))
                        .on_open_change(move |open, _, _| on_open.borrow_mut().push(*open)),
                )
                .child(
                    Selector::new("readonly", "Plan")
                        .width(px(260.0))
                        .read_only(true)
                        .value("Team")
                        .options(["Starter", "Team"])
                        .on_open_change({
                            let on_open = opened.clone();
                            move |open, _, _| on_open.borrow_mut().push(*open)
                        }),
                )
                .into_any_element()
        }
    });
    activate(cx);
    press(cx, "tab");
    // Typing while closed seeds search and opens the popup.
    press_settled(cx, "c");
    assert_eq!(*opened.borrow(), [true]);
    // ArrowDown highlights the only filtered match ("Cherry") and Enter picks it.
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(value.borrow().as_deref(), Some("Cherry"));
    assert_eq!(*opened.borrow(), [true, false]);

    // Move to the read-only selector: neither Down nor Enter opens it.
    press(cx, "tab");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*opened.borrow(), [true, false]);
}

#[gpui::test]
fn tab_reaches_the_clear_button_of_a_selectors_search(cx: &mut TestAppContext) {
    let picked = Rc::new(Cell::new(0));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (picked, opened) = (picked.clone(), opened.clone());
        move || {
            let (picked, opened) = (picked.clone(), opened.clone());
            Selector::new("fruit", "Fruit")
                .width(px(260.0))
                .has_search(true)
                .options(["Apple", "Banana", "Blueberry"])
                .on_change(move |_, _, _| picked.set(picked.get() + 1))
                .on_open_change(move |open, _, _| opened.borrow_mut().push(*open))
                .into_any_element()
        }
    });
    let clear = Some("Clear Search options");
    activate(cx);
    press(cx, "tab");
    press_settled(cx, "b");
    press_settled(cx, "down");
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), clear);
    press_settled(cx, "shift-tab");
    assert_eq!(focused_button(cx), None, "back in the search");
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), clear);
    assert_eq!(*opened.borrow(), [true], "all without closing the list");
    // Enter empties the search, not picking the option the keys were on.
    press_settled(cx, "enter");
    assert_eq!((picked.get(), focused_button(cx)), (0, None));
    assert_eq!(*opened.borrow(), [true]);
    // With no search to clear, and from the clear button, Tab closes.
    press_settled(cx, "tab");
    assert_eq!(*opened.borrow(), [true, false]);
    press_settled(cx, "b");
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), clear);
    press_settled(cx, "tab");
    assert_eq!(*opened.borrow(), [true, false, true, false]);
}

#[gpui::test]
fn closed_selectors_tell_screen_readers_their_value(cx: &mut TestAppContext) {
    use gpui_asterism::{ComplexSelector, MultiSelectorTriggerDisplay};
    let cx = mount(cx, || {
        let teams = |id: &'static str, display| {
            MultiSelector::new(id, id)
                .value(["design", "web"])
                .options([
                    SelectorOption::new("design", "Design"),
                    SelectorOption::new("web", "Web"),
                ])
                .trigger_display(display)
        };
        div()
            .child(
                Selector::new("fruit", "Fruit")
                    .option(SelectorOption::new("apple", "Apple"))
                    .value("apple"),
            )
            .child(Selector::new("plan", "Plan").options(["Team"]))
            .child(teams("Count", MultiSelectorTriggerDisplay::Count))
            .child(teams("Badges", MultiSelectorTriggerDisplay::Badges).max_badges(1))
            .child(
                teams("Format", MultiSelectorTriggerDisplay::Labels)
                    .format_value(|items| format!("{} teams", items.len()).into()),
            )
            .child(ComplexSelector::new("berth", "Berth").trigger_label("B12"))
            .into_any_element()
    });
    let mut value = |label| written_node(cx, label).value().map(str::to_owned);
    assert_eq!(value("Fruit").as_deref(), Some("Apple"));
    assert_eq!(value("Plan"), None, "a placeholder is no value");
    assert_eq!(value("Count").as_deref(), Some("2 selected"));
    assert_eq!(value("Badges").as_deref(), Some("Design, Web"));
    assert_eq!(value("Format").as_deref(), Some("2 teams"));
    assert_eq!(value("Berth").as_deref(), Some("B12"));
}

type Picked = Rc<RefCell<Vec<SharedString>>>;

/// A controlled MultiSelector over Design, Web (disabled), Sales and Legal,
/// configured by `with`.
fn mount_multi_selector<'a>(
    cx: &'a mut TestAppContext,
    value: &[&'static str],
    with: impl Fn(MultiSelector) -> MultiSelector + 'static,
) -> (&'a mut VisualTestContext, Picked, Rc<RefCell<Vec<bool>>>) {
    let picked: Picked = Rc::new(RefCell::new(
        value.iter().map(|v| SharedString::from(*v)).collect(),
    ));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (picked, opened) = (picked.clone(), opened.clone());
        move || {
            let (on_change, on_open) = (picked.clone(), opened.clone());
            with(
                MultiSelector::new("teams", "Teams")
                    .width(px(260.0))
                    .value(picked.borrow().clone())
                    .options([
                        SelectorOption::new("design", "Design"),
                        SelectorOption::new("web", "Web").disabled(true),
                        SelectorOption::new("sales", "Sales"),
                        SelectorOption::new("legal", "Legal"),
                    ])
                    .on_change(move |next, _, _| *on_change.borrow_mut() = next.to_vec())
                    .on_open_change(move |open, _, _| on_open.borrow_mut().push(*open)),
            )
            .into_any_element()
        }
    });
    activate(cx);
    press(cx, "tab");
    (cx, picked, opened)
}

#[gpui::test]
fn multi_selector_toggles_by_keyboard_and_stays_open(cx: &mut TestAppContext) {
    let (cx, picked, opened) = mount_multi_selector(cx, &[], |s| s.has_clear(true));
    press_settled(cx, "down");
    assert_eq!(*opened.borrow(), [true]);
    press_settled(cx, "space");
    assert_eq!(*picked.borrow(), ["design"]);
    // Down skips Web, which is disabled.
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["design", "sales"]);
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["design"]);
    // A letter moves to the row it starts.
    press_settled(cx, "l");
    press_settled(cx, "space");
    assert_eq!(*picked.borrow(), ["design", "legal"]);
    assert_eq!(*opened.borrow(), [true], "a choice leaves the list open");
    press_settled(cx, "escape");
    assert_eq!(*opened.borrow(), [true, false]);
    // Focus is back on the trigger, where Backspace clears.
    press_settled(cx, "backspace");
    assert!(picked.borrow().is_empty());
}

#[gpui::test]
fn multi_selector_lists_the_selection_first_from_the_next_opening(cx: &mut TestAppContext) {
    let (cx, picked, _) = mount_multi_selector(cx, &["legal"], |s| s);
    // Legal is selected, so it opens as the first row.
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert!(picked.borrow().is_empty());
    // It keeps its place until the list closes.
    press_settled(cx, "down");
    press_settled(cx, "home");
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["legal"]);
    press_settled(cx, "enter");
    press_settled(cx, "escape");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["design"]);
}

#[gpui::test]
fn multi_selector_select_all_leaves_disabled_options(cx: &mut TestAppContext) {
    let (cx, picked, _) = mount_multi_selector(cx, &["web", "sales"], |s| s.has_select_all(true));
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["web", "sales", "design", "legal"]);
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["web"]);
}

#[gpui::test]
fn multi_selector_searches_and_creates(cx: &mut TestAppContext) {
    let created: Picked = Rc::default();
    let on_create = created.clone();
    let (cx, picked, opened) = mount_multi_selector(cx, &[], move |s| {
        let on_create = on_create.clone();
        s.has_search(true)
            .has_create(true)
            .on_create(move |text, _, _| on_create.borrow_mut().push(text.clone()))
    });
    press_settled(cx, "enter");
    assert_eq!(*opened.borrow(), [true]);
    // "sa" leaves Sales, after the row that offers to create "sa".
    cx.simulate_input("sa");
    settle(cx);
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["sales"]);
    // With no row highlighted, Enter creates what was typed and clears it.
    cx.simulate_input("les team");
    settle(cx);
    press_settled(cx, "enter");
    assert_eq!(*created.borrow(), ["sales team"]);
    assert_eq!(*picked.borrow(), ["sales", "sales team"]);
    // With the search empty again, Design is the first enabled row.
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["sales", "sales team", "design"]);
    assert_eq!(*opened.borrow(), [true]);
}

#[gpui::test]
fn multi_selector_keeps_typing_in_the_search_after_a_press_between_rows(cx: &mut TestAppContext) {
    let (cx, picked, opened) = mount_multi_selector(cx, &[], |s| s.has_search(true));
    press_settled(cx, "enter");
    // The entrance paints nothing until the clock moves.
    wait(cx, 300);
    let (left, top) = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .map(|q| q.bounds)
            .find(|b| b.size.width.0 / scale == 260.0 && b.size.height.0 / scale > 100.0)
            .map(|b| (b.origin.x.0 / scale, b.origin.y.0 / scale))
            .expect("the popup's surface")
    });
    // The padding above the search input, then the padding above the first
    // row, under the 40px search row and its divider.
    for offset in [2.0, 43.0] {
        click(cx, left + 130.0, top + offset);
        settle(cx);
        cx.simulate_input("l");
        settle(cx);
    }
    // "ll" matches nothing, so both letters reached the search field.
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert!(picked.borrow().is_empty());
    press_settled(cx, "backspace");
    press_settled(cx, "backspace");
    cx.simulate_input("legal");
    settle(cx);
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["legal"]);
    assert_eq!(*opened.borrow(), [true]);
}

/// The app's own control opens the list, which takes the keys meanwhile and
/// gives focus back to that control.
#[gpui::test]
fn multi_selector_opens_from_the_apps_own_control(cx: &mut TestAppContext) {
    for has_search in [false, true] {
        let mut cx = cx.clone();
        let drawn_open = Rc::new(Cell::new(false));
        let seen = drawn_open.clone();
        let (cx, picked, opened) = mount_multi_selector(&mut cx, &[], move |s| {
            let seen = seen.clone();
            s.has_search(has_search).render_trigger(move |open, _, _| {
                seen.set(open);
                Button::new("own", "Labels")
            })
        });
        press_settled(cx, "enter");
        assert_eq!(*opened.borrow(), [true]);
        assert!(drawn_open.get());
        if has_search {
            cx.simulate_input("leg");
            settle(cx);
            press_settled(cx, "down");
            press_settled(cx, "enter");
            assert_eq!(*picked.borrow(), ["legal"]);
        } else {
            // Down skips Web, which is disabled; a letter moves too.
            press_settled(cx, "down");
            press_settled(cx, "enter");
            press_settled(cx, "l");
            press_settled(cx, "space");
            assert_eq!(*picked.borrow(), ["sales", "legal"]);
        }
        assert_eq!(*opened.borrow(), [true], "a choice leaves the list open");
        press_settled(cx, "escape");
        assert_eq!(*opened.borrow(), [true, false]);
        assert!(!drawn_open.get());
        // Focus is back on the control: Down opens the list from there.
        press_settled(cx, "down");
        assert_eq!(*opened.borrow(), [true, false, true]);
        press_settled(cx, "tab");
        assert_eq!(*opened.borrow(), [true, false, true, false]);
        click(cx, 20.0, 16.0);
        settle(cx);
        assert_eq!(opened.borrow().last(), Some(&true));
        click(cx, 20.0, 16.0);
        settle(cx);
        assert_eq!(opened.borrow().len(), 6);
        assert_eq!(opened.borrow().last(), Some(&false));
    }
}

#[gpui::test]
fn a_searchable_list_opened_by_the_app_takes_typing(cx: &mut TestAppContext) {
    for by_default in [false, true] {
        let mut cx = cx.clone();
        let picked: Picked = Rc::default();
        let store = picked.clone();
        let cx = mount_in_root(&mut cx, move || {
            let store = store.clone();
            MultiSelector::new("teams", "Teams")
                .options(["Design", "Sales", "Legal"])
                .has_search(true)
                .map(|s| match by_default {
                    true => s.default_open(true),
                    false => s.open(true),
                })
                .on_change(move |next, _, _| *store.borrow_mut() = next.to_vec())
                .into_any_element()
        });
        activate(cx);
        settle(cx);
        cx.simulate_input("leg");
        settle(cx);
        press_settled(cx, "down");
        press_settled(cx, "enter");
        assert_eq!(*picked.borrow(), ["Legal"], "by default: {by_default}");
    }
}

#[gpui::test]
fn a_list_closed_by_read_only_stays_closed(cx: &mut TestAppContext) {
    let read_only = Rc::new(Cell::new(false));
    let (cx, _, opened) = mount_multi_selector(cx, &[], {
        let read_only = read_only.clone();
        move |s| s.read_only(read_only.get())
    });
    press_settled(cx, "enter");
    for locked in [true, false] {
        read_only.set(locked);
        cx.update(|window, _| window.refresh());
        settle_layers(cx);
        assert_eq!(*opened.borrow(), [true, false], "read-only: {locked}");
        assert_eq!(open_layers(cx), 0);
    }
}

#[gpui::test]
fn a_press_on_a_selectors_clear_button_moves_no_focus(cx: &mut TestAppContext) {
    for multiple in [false, true] {
        let value = Rc::new(Cell::new(Some("One")));
        let store = value.clone();
        let cx = mount_in_root(cx, move || {
            let store = store.clone();
            let selector = if multiple {
                MultiSelector::new("f", "F")
                    .options(["One", "Two"])
                    .value(store.get())
                    .has_clear(true)
                    .on_change(move |_, _, _| store.set(None))
                    .into_any_element()
            } else {
                Selector::new("f", "F")
                    .options(["One", "Two"])
                    .when_some(store.get(), Selector::value)
                    .has_clear(true)
                    .on_clear(move |(), _, _| store.set(None))
                    .into_any_element()
            };
            div()
                .child(Button::new("before", "Before"))
                .child(selector)
                .into_any_element()
        });
        activate(cx);
        press(cx, "tab");
        let clear = cx.update(|window, _| {
            let found = window.find_all_by_role(Role::Button);
            let mut labels = found
                .iter()
                .filter_map(|e| e.label().map(|l| l.to_string()));
            labels.find(|l| l.contains("Clear")).unwrap()
        });
        click_label(cx, &clear);
        settle(cx);
        assert_eq!(value.get(), None);
        assert_eq!(focused_label(cx).as_deref(), Some("Before"), "{multiple}");
    }
}

#[gpui::test]
fn a_multi_selector_counts_disabled_options_too(cx: &mut TestAppContext) {
    let says = |cx: &mut VisualTestContext| -> Vec<String> {
        announced(cx).into_iter().map(|(text, _)| text).collect()
    };
    let (cx, _, _) = mount_multi_selector(cx, &["design", "sales"], |s| {
        s.has_search(true).has_create(true)
    });
    press_settled(cx, "enter");
    cx.simulate_input("legal");
    settle(cx);
    press_settled(cx, "down");
    press_settled(cx, "enter");
    let said = says(cx);
    assert!(said.iter().any(|s| s == "3 of 4 selected"), "{said:?}");
    for _ in 0..5 {
        press_settled(cx, "backspace");
    }
    cx.simulate_input("web");
    settle(cx);
    let said = says(cx);
    assert!(said.iter().any(|s| s.starts_with("1 ")), "{said:?}");
    cx.simulate_input("x");
    settle(cx);
    let said = says(cx);
    assert!(said.iter().any(|s| s.contains("webx")), "{said:?}");
}

/// A press on a selector that can't open leaves focus on what was pressed.
#[gpui::test]
fn a_press_on_a_multi_selector_that_stays_closed_keeps_focus(cx: &mut TestAppContext) {
    for own in [false, true] {
        for has_search in [false, true] {
            let mut cx = cx.clone();
            let (cx, _, opened) = mount_multi_selector(&mut cx, &[], move |s| {
                s.read_only(true)
                    .label_hidden(true)
                    .has_search(has_search)
                    .when(own, |s| {
                        s.render_trigger(|_, _, _| Button::new("own", "Labels"))
                    })
            });
            let focused = cx.update(|window, cx| window.focused(cx));
            assert!(focused.is_some());
            click(cx, 20.0, 16.0);
            settle(cx);
            assert_eq!(cx.update(|window, cx| window.focused(cx)), focused);
            press_settled(cx, "enter");
            assert_eq!(cx.update(|window, cx| window.focused(cx)), focused);
            assert!(opened.borrow().is_empty());
        }
    }
}

/// As above, for the selectors it shares its trigger with.
#[gpui::test]
fn a_press_on_a_selector_that_stays_closed_keeps_focus(cx: &mut TestAppContext) {
    for complex in [false, true] {
        let mut cx = cx.clone();
        let cx = mount_in_root(&mut cx, move || {
            if complex {
                gpui_asterism::ComplexSelector::new("berth", "Berth")
                    .label_hidden(true)
                    .disabled(true)
                    .into_any_element()
            } else {
                Selector::new("fruit", "Fruit")
                    .label_hidden(true)
                    .read_only(true)
                    .has_search(true)
                    .options(["Apple"])
                    .into_any_element()
            }
        });
        activate(cx);
        press(cx, "tab");
        let focused = cx.update(|window, cx| window.focused(cx));
        assert!(focused.is_some());
        click(cx, 20.0, 16.0);
        settle(cx);
        assert_eq!(cx.update(|window, cx| window.focused(cx)), focused);
    }
}

#[gpui::test]
fn multi_selector_disabled_and_readonly_stay_closed(cx: &mut TestAppContext) {
    for read_only in [false, true] {
        let mut cx = cx.clone();
        let (cx, picked, opened) = mount_multi_selector(&mut cx, &["design"], move |s| {
            s.has_clear(true).disabled(!read_only).read_only(read_only)
        });
        for key in ["down", "enter", "space", "d", "backspace"] {
            press_settled(cx, key);
        }
        assert!(opened.borrow().is_empty());
        assert_eq!(*picked.borrow(), ["design"]);
    }
}

#[gpui::test]
fn side_nav_collapse_toggles_between_expanded_and_rail(cx: &mut TestAppContext) {
    let nav_width: Rc<Cell<f32>> = Rc::new(Cell::new(0.0));
    let toggle_center: Rc<Cell<Option<gpui::Point<gpui::Pixels>>>> = Rc::new(Cell::new(None));
    let iconless_painted: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let events: Rc<RefCell<Vec<bool>>> = Rc::new(RefCell::new(Vec::new()));

    let cx = mount_in_root(cx, {
        let (nav_width, toggle_center, iconless_painted, events) = (
            nav_width.clone(),
            toggle_center.clone(),
            iconless_painted.clone(),
            events.clone(),
        );
        move || {
            let (w_cell, t_cell, iconless_cell, ev_ref) = (
                nav_width.clone(),
                toggle_center.clone(),
                iconless_painted.clone(),
                events.clone(),
            );
            div()
                .flex()
                .items_start()
                .child(
                    div()
                        .relative()
                        .h(px(260.0))
                        .child(
                            SideNav::new("test-nav")
                                .collapsible(true)
                                .on_collapsed_change(move |next, _, _| {
                                    ev_ref.borrow_mut().push(*next);
                                })
                                .header(
                                    SideNavHeading::new("head", "App").header_end_content(
                                        div()
                                            .relative()
                                            .child(
                                                SideNavCollapseButton::new("custom-toggle")
                                                    .size(ElementSize::Sm),
                                            )
                                            .child(
                                                gpui_asterism::canvas(
                                                    move |bounds, _, _| {
                                                        t_cell.set(Some(bounds.center()));
                                                    },
                                                    |_, _, _, _| {},
                                                )
                                                .absolute()
                                                .inset_0(),
                                            ),
                                    ),
                                )
                                .has_collapse_button(false)
                                .child(
                                    SideNavSection::new("Main")
                                        .child(
                                            SideNavItem::new("with-icon", "Search")
                                                .icon_named("search")
                                                .selected(true),
                                        )
                                        .child(
                                            SideNavItem::new("no-icon", "Plain").end_content(
                                                gpui_asterism::canvas(
                                                    move |_, _, _| iconless_cell.set(true),
                                                    |_, _, _, _| {},
                                                )
                                                .size(px(4.0)),
                                            ),
                                        ),
                                ),
                        )
                        .child(
                            gpui_asterism::canvas(
                                move |bounds, _, _| w_cell.set(f32::from(bounds.size.width)),
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .size_full(),
                        ),
                )
                .into_any_element()
        }
    });

    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(nav_width.get(), 260.0, "starts expanded at 260px");
    assert!(
        iconless_painted.get(),
        "iconless item renders while expanded"
    );

    let btn = toggle_center.get().expect("collapse button measured");
    click(cx, f32::from(btn.x), f32::from(btn.y));
    settle(cx);
    wait(cx, 1000);
    settle(cx);
    iconless_painted.set(false);
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let rail_width = cx.update(|_, cx| cx.tokens().space.s12);
    assert_eq!(*events.borrow(), [true], "clicked toggle at {btn:?}");
    assert_eq!(nav_width.get(), rail_width, "collapses to spacing-12 rail");
    assert!(
        !iconless_painted.get(),
        "items without an icon are omitted in collapsed rail"
    );
}

/// A collapsible nav, its rows with and without an icon, beside a field.
fn nav_to_collapse(
    collapsed: &Rc<Cell<bool>>,
    has_button: bool,
) -> impl Fn() -> AnyElement + 'static {
    let collapsed = collapsed.clone();
    move || {
        div()
            .flex()
            .child(
                SideNav::new("rail-nav")
                    .h(px(260.0))
                    .collapsible(true)
                    .collapsed(collapsed.get())
                    .has_collapse_button(has_button)
                    .child(SideNavItem::new("search", "Search").icon_named("search"))
                    .child(SideNavItem::new("plain", "Plain")),
            )
            .child(Button::new("beside", "Beside"))
            .into_any_element()
    }
}

#[gpui::test]
fn a_nav_that_collapses_over_focus_hands_it_to_its_toggle(cx: &mut TestAppContext) {
    let collapsed = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, nav_to_collapse(&collapsed, true));
    let mut collapse_from = |label: &str| {
        collapsed.set(false);
        cx.update(|window, _| window.refresh());
        settle(cx);
        for _ in 0..8 {
            if focused_label(cx).as_deref() == Some(label) {
                break;
            }
            press(cx, "tab");
        }
        assert_eq!(focused_label(cx).as_deref(), Some(label));
        collapsed.set(true);
        cx.update(|window, _| window.refresh());
        settle(cx);
        cx.update(|window, cx| window.simulate_next_frame(cx));
        settle(cx);
        focused_label(cx)
    };
    assert_eq!(collapse_from("Plain").as_deref(), Some("Expand sidebar"));
    assert_eq!(
        collapse_from("Search").as_deref(),
        Some("Search"),
        "a row the rail keeps keeps focus"
    );
    assert_eq!(collapse_from("Beside").as_deref(), Some("Beside"));
}

#[gpui::test]
fn a_nav_without_a_toggle_keeps_focus_in_its_rail(cx: &mut TestAppContext) {
    let collapsed = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, nav_to_collapse(&collapsed, false));
    press(cx, "tab");
    press(cx, "tab");
    assert_eq!(focused_label(cx).as_deref(), Some("Plain"));
    collapsed.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    cx.update(|window, cx| window.simulate_next_frame(cx));
    settle(cx);
    assert_eq!(focused_label(cx).as_deref(), Some("Search"));
}

#[gpui::test]
fn side_nav_nested_items_toggle_and_split_action_separates_clicks(cx: &mut TestAppContext) {
    let parent_clicks: Rc<Cell<usize>> = Rc::new(Cell::new(0));
    let child_painted: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let row_bounds: Rc<Cell<Option<gpui::Bounds<gpui::Pixels>>>> = Rc::new(Cell::new(None));

    let cx = mount_in_root(cx, {
        let (parent_clicks, child_painted, row_bounds) = (
            parent_clicks.clone(),
            child_painted.clone(),
            row_bounds.clone(),
        );
        move || {
            let (p_clicks, c_paint, r_bounds) = (
                parent_clicks.clone(),
                child_painted.clone(),
                row_bounds.clone(),
            );
            div()
                .flex()
                .items_start()
                .child(
                    SideNav::new("nested-nav").h(px(240.0)).child(
                        div()
                            .relative()
                            .child(
                                SideNavItem::new("group", "Projects")
                                    .collapsible(true)
                                    .default_collapsed(true)
                                    .on_click(move |_, _, _| {
                                        p_clicks.set(p_clicks.get() + 1);
                                    })
                                    .child(
                                        SideNavItem::new("sub", "Alpha").end_content(
                                            gpui_asterism::canvas(
                                                move |_, _, _| c_paint.set(true),
                                                |_, _, _, _| {},
                                            )
                                            .size(px(4.0)),
                                        ),
                                    ),
                            )
                            .child(
                                gpui_asterism::canvas(
                                    move |bounds, _, _| r_bounds.set(Some(bounds)),
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .top_0()
                                .left_0()
                                .right_0()
                                .h(px(32.0)),
                            ),
                    ),
                )
                .into_any_element()
        }
    });

    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(!child_painted.get(), "starts collapsed");

    let bounds = row_bounds.get().expect("row measured");
    let mid_y = f32::from(bounds.center().y);
    // Click primary area (left side): fires on_click, stays collapsed.
    click(cx, f32::from(bounds.left()) + 24.0, mid_y);
    settle(cx);
    assert_eq!(parent_clicks.get(), 1);
    assert!(!child_painted.get(), "primary click does not toggle");

    // Click independent chevron button at trailing edge: expands without firing on_click.
    click(cx, f32::from(bounds.right()) - 18.0, mid_y);
    wait(cx, 500);
    settle(cx);
    assert_eq!(
        parent_clicks.get(),
        1,
        "chevron click does not fire primary on_click"
    );
    assert!(child_painted.get(), "chevron click expands nested child");

    // Clicking chevron again collapses it back.
    click(cx, f32::from(bounds.right()) - 18.0, mid_y);
    wait(cx, 500);
    child_painted.set(false);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        !child_painted.get(),
        "second chevron click collapses nested child"
    );

    // The primary area is as tall as the row, not as its text.
    for y in [bounds.top() + px(2.0), bounds.bottom() - px(2.0)] {
        let before = parent_clicks.get();
        click(cx, f32::from(bounds.left()) + 24.0, f32::from(y));
        assert_eq!(parent_clicks.get(), before + 1, "a press at {y:?}");
    }
}

#[gpui::test]
fn side_nav_names_its_controls_and_tells_which_are_open(cx: &mut TestAppContext) {
    let railed = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let railed = railed.clone();
        move || {
            SideNav::new("nav")
                .collapsible(true)
                .collapsed(railed.get())
                .header(
                    SideNavHeading::new("heading", "Harbor")
                        .icon(div().size(px(16.0)))
                        .menu(Button::new("switch", "Switch port")),
                )
                .child(
                    SideNavItem::new("home", "Home")
                        .icon_named("search")
                        .href("https://example.com"),
                )
                .child(
                    SideNavItem::new("ships", "Ships")
                        .icon_named("search")
                        .child(SideNavItem::new("ferries", "Ferries")),
                )
                .child(
                    SideNavItem::new("crew", "Crew")
                        .default_collapsed(true)
                        .on_click(|_, _, _| {})
                        .child(SideNavItem::new("pilots", "Pilots")),
                )
                .into_any_element()
        }
    });
    activate(cx);
    let state = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| {
            let control = window.find_by_label(label);
            (control.role(), control.expanded())
        })
    };
    let shown = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| window.try_find_by_label(label).is_some())
    };
    assert_eq!(state(cx, "Home"), (Some(Role::Link), None));
    assert_eq!(state(cx, "Ships"), (Some(Role::Button), Some(true)));
    assert_eq!(state(cx, "Ferries"), (Some(Role::Button), None));
    assert_eq!(state(cx, "Crew"), (Some(Role::Button), None));
    assert_eq!(state(cx, "Expand Crew").1, Some(false));
    click_label(cx, "Expand Crew");
    assert_eq!(state(cx, "Collapse Crew").1, Some(true));
    wait(cx, 500);
    settle(cx);
    assert!(shown(cx, "Pilots"));
    click_label(cx, "Ships");
    assert_eq!(state(cx, "Ships").1, Some(false));

    let menu = "Harbor, Open menu";
    assert_eq!(state(cx, menu), (Some(Role::Button), Some(false)));
    cx.update(|window, cx| window.blur(cx));
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert_eq!(state(cx, menu).1, Some(true), "the first tab stop opens it");
    assert!(shown(cx, "Switch port"));
    press_settled(cx, "escape");
    assert_eq!(state(cx, menu).1, Some(false));
    assert!(!shown(cx, "Switch port"));
    click_label(cx, menu);
    assert!(shown(cx, "Switch port"), "a press opens it once");
    press_settled(cx, "escape");

    railed.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(state(cx, "Harbor"), (Some(Role::Button), Some(false)));
    assert_eq!(state(cx, "Home").0, Some(Role::Link));
    assert_eq!(state(cx, "Ships").1, Some(false));
    click_label(cx, "Ships");
    assert_eq!(state(cx, "Ships").1, Some(true));
    assert!(shown(cx, "Ferries"));
}

#[gpui::test]
fn a_disabled_side_nav_item_still_shows_its_children(cx: &mut TestAppContext) {
    let railed = Rc::new(Cell::new(false));
    let clicks = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let (railed, clicks) = (railed.clone(), clicks.clone());
        move || {
            let clicks = clicks.clone();
            SideNav::new("nav")
                .collapsed(railed.get())
                .child(
                    SideNavItem::new("ships", "Ships")
                        .icon_named("search")
                        .default_collapsed(true)
                        .disabled(true)
                        .child(SideNavItem::new("ferries", "Ferries")),
                )
                .child(
                    SideNavItem::new("crew", "Crew")
                        .default_collapsed(true)
                        .disabled(true)
                        .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                        .child(SideNavItem::new("pilots", "Pilots")),
                )
                .into_any_element()
        }
    });
    activate(cx);
    click_label(cx, "Ships");
    wait(cx, 500);
    assert!(is_shown(cx, "Ferries"), "the row is its expand control");
    click_label(cx, "Expand Crew");
    wait(cx, 500);
    assert!(is_shown(cx, "Pilots"));
    click_label(cx, "Crew");
    assert_eq!(clicks.get(), 0, "its own action stays disabled");

    railed.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert!(!is_shown(cx, "Ferries"));
    click_label(cx, "Ships");
    assert!(is_shown(cx, "Ferries"), "the rail's flyout opens");
}

#[gpui::test]
fn a_rail_items_flyout_opens_beside_it_and_its_items_answer(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            SideNav::new("nav")
                .collapsed(true)
                .child(
                    SideNavItem::new("ships", "Ships")
                        .icon_named("search")
                        .child(
                            SideNavItem::new("ferries", "Ferries")
                                .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                        ),
                )
                .into_any_element()
        }
    });
    activate(cx);
    let bounds = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| window.find_by_label(label).bounds())
    };
    click_label(cx, "Ships");
    settle_layers(cx);
    let (ships, ferries) = (bounds(cx, "Ships"), bounds(cx, "Ferries"));
    click_label(cx, "Ferries");
    assert_eq!(clicks.get(), 1);
    assert!(!is_shown(cx, "Ferries"), "a press closes the flyout");
    assert!(ferries.left() > ships.right(), "{ferries:?} {ships:?}");

    // The keyboard reaches its items, and gets the button back.
    cx.update(|window, cx| window.blur(cx));
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    settle_layers(cx);
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Ferries"));
    press_settled(cx, "enter");
    assert_eq!(clicks.get(), 2);
    assert!(!is_shown(cx, "Ferries"));
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Ships"));

    // The pointer opens it, and closes it by leaving.
    hover(cx, 290.0, 290.0);
    wait(cx, 500);
    let (x, y) = (f32::from(ships.center().x), f32::from(ships.center().y));
    hover(cx, x, y);
    assert!(!is_shown(cx, "Ferries"), "not at once");
    wait(cx, 200);
    settle_layers(cx);
    assert!(is_shown(cx, "Ferries"));
    hover(cx, 290.0, 290.0);
    wait(cx, 500);
    assert!(!is_shown(cx, "Ferries"));
}

/// The name of the focused control among those of `role`.
fn focused_of(cx: &mut VisualTestContext, role: Role) -> Option<String> {
    cx.update(|window, _| {
        window
            .find_all_by_role(role)
            .iter()
            .find(|control| control.focused() == Some(true))
            .map(|control| control.label().unwrap().to_string())
    })
}

fn is_shown(cx: &mut VisualTestContext, label: &str) -> bool {
    settle(cx);
    cx.update(|window, _| window.try_find_by_label(label).is_some())
}

#[gpui::test]
fn top_nav_items_are_links_or_buttons_and_disabled_ones_only_take_focus(cx: &mut TestAppContext) {
    let presses = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let presses = presses.clone();
        move || {
            let count = {
                let presses = presses.clone();
                move || presses.set(presses.get() + 1)
            };
            let press = count.clone();
            TopNav::new("nav")
                .child(TopNavItem::new("docs", "Docs").href("https://example.com/docs"))
                .child(
                    TopNavItem::new("search", "Search")
                        .icon_named("search")
                        .icon_only(true)
                        .on_click(move |_, _, _| press()),
                )
                .child(
                    TopNavItem::new("soon", "Soon")
                        .disabled(true)
                        .on_click(move |_, _, _| count()),
                )
                .child(
                    TopNavItem::new("old", "Old")
                        .disabled(true)
                        .href("https://example.com/old"),
                )
                .into_any_element()
        }
    });
    cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
    activate(cx);
    let state = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| {
            let control = window.find_by_label(label);
            (control.role(), control.disabled() == Some(true))
        })
    };
    assert_eq!(
        state(cx, "Top navigation").0,
        Some(Role::Navigation),
        "a landmark, named"
    );
    assert_eq!(state(cx, "Docs"), (Some(Role::Link), false));
    assert_eq!(state(cx, "Search"), (Some(Role::Button), false));
    assert_eq!(state(cx, "Soon"), (Some(Role::Button), true));
    assert_eq!(state(cx, "Old"), (Some(Role::Link), true));

    click_label(cx, "Search");
    click_label(cx, "Soon");
    click_label(cx, "Old");
    assert_eq!(presses.get(), 1);
    assert_eq!(cx.opened_url(), None);

    cx.update(|window, cx| window.blur(cx));
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
    press(cx, "tab");
    press(cx, "space");
    assert_eq!(presses.get(), 2);
    press(cx, "tab");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Soon"));
    press(cx, "enter");
    press(cx, "space");
    assert_eq!(presses.get(), 2, "a disabled item stays inert");
    press(cx, "tab");
    assert_eq!(focused_of(cx, Role::Link).as_deref(), Some("Old"));
    press(cx, "enter");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
}

/// A bar whose heading opens a menu holding a "Switch port" button, before
/// an "After" item.
fn heading_menu(
    configure: impl Fn(TopNavHeading) -> TopNavHeading + 'static,
) -> impl Fn() -> AnyElement + 'static {
    move || {
        TopNav::new("nav")
            .heading(configure(
                TopNavHeading::new("heading")
                    .heading("Harbor")
                    .menu(Button::new("switch", "Switch port")),
            ))
            .child(TopNavItem::new("after", "After").on_click(|_, _, _| {}))
            .into_any_element()
    }
}

const HEADING_MENU: &str = "Harbor, Open menu";

#[gpui::test]
fn a_top_nav_heading_opens_its_menu_by_keyboard(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, heading_menu(|heading| heading));
    cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
    activate(cx);
    press_settled(cx, "tab");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some(HEADING_MENU));
    for key in ["enter", "space"] {
        press_settled(cx, key);
        wait(cx, 1000);
        assert!(is_shown(cx, "Switch port"), "{key} opens it for good");
        assert_eq!(
            focused_of(cx, Role::Button).as_deref(),
            Some("Switch port"),
            "{key}: focus goes past the heading, to the menu"
        );
        press_settled(cx, "escape");
        assert!(!is_shown(cx, "Switch port"));
        assert_eq!(
            focused_of(cx, Role::Button).as_deref(),
            Some(HEADING_MENU),
            "{key}: Escape gives focus back"
        );
    }
}

#[gpui::test]
fn a_top_nav_heading_opens_its_menu_on_hover(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, heading_menu(|heading| heading));
    cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
    activate(cx);
    let (x, y) = center_of(cx, HEADING_MENU);
    let away = (700.0, 500.0);

    // Focus stays where it was, and leaving closes the menu after a while.
    click_label(cx, "After");
    hover(cx, x, y);
    assert!(is_shown(cx, "Switch port"));
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("After"));
    hover(cx, away.0, away.1);
    wait(cx, 150);
    assert!(is_shown(cx, "Switch port"), "not at once");
    wait(cx, 100);
    assert!(!is_shown(cx, "Switch port"));

    // The pointer may cross to the menu, which keeps it open.
    wait(cx, 300);
    hover(cx, x, y);
    assert!(is_shown(cx, "Switch port"));
    let (menu_x, menu_y) = center_of(cx, "Switch port");
    hover(cx, menu_x, menu_y);
    wait(cx, 1000);
    assert!(is_shown(cx, "Switch port"));
    hover(cx, away.0, away.1);
    wait(cx, 250);
    assert!(!is_shown(cx, "Switch port"));

    // A press soon after keeps it open once the pointer leaves.
    wait(cx, 300);
    hover(cx, x, y);
    settle(cx);
    click(cx, x, y);
    assert!(is_shown(cx, "Switch port"), "the press confirms it");
    hover(cx, away.0, away.1);
    wait(cx, 1000);
    assert!(is_shown(cx, "Switch port"));

    // A second press closes it, and it does not open under the pointer
    // that did.
    hover(cx, x, y);
    settle(cx);
    click(cx, x, y);
    assert!(!is_shown(cx, "Switch port"));
    hover(cx, x + 1.0, y);
    assert!(!is_shown(cx, "Switch port"));
}

#[gpui::test]
fn a_menu_opened_on_hover_answers_the_keyboard(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, heading_menu(|heading| heading));
    cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
    activate(cx);
    let (x, y) = center_of(cx, HEADING_MENU);

    // Escape closes it, wherever focus is.
    click_label(cx, "After");
    hover(cx, x, y);
    assert!(is_shown(cx, "Switch port"));
    press_settled(cx, "escape");
    assert!(!is_shown(cx, "Switch port"));
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("After"));

    // Enter on the heading goes into it, and it stays once the pointer
    // leaves.
    cx.update(|window, cx| window.blur(cx));
    press_settled(cx, "tab");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some(HEADING_MENU));
    hover(cx, 700.0, 500.0);
    wait(cx, 300);
    hover(cx, x, y);
    settle(cx);
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some(HEADING_MENU));
    wait(cx, 1000);
    press_settled(cx, "enter");
    assert!(is_shown(cx, "Switch port"));
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Switch port"));
    hover(cx, 700.0, 500.0);
    wait(cx, 1000);
    assert!(is_shown(cx, "Switch port"));
    press_settled(cx, "escape");
    assert!(!is_shown(cx, "Switch port"));
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some(HEADING_MENU));
}

#[gpui::test]
fn links_in_a_top_nav_heading_do_not_open_its_menu(cx: &mut TestAppContext) {
    let cx = mount_in_root(
        cx,
        heading_menu(|heading| {
            heading
                .heading_href("https://example.com/harbor")
                .subheading("Port team")
                .subheading_href("https://example.com/team")
        }),
    );
    cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
    activate(cx);
    press_settled(cx, "tab");
    assert_eq!(focused_of(cx, Role::Link).as_deref(), Some("Harbor"));
    press_settled(cx, "enter");
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/harbor")
    );
    assert!(!is_shown(cx, "Switch port"));
    press_settled(cx, "tab");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some(HEADING_MENU));
    press_settled(cx, "tab");
    assert_eq!(focused_of(cx, Role::Link).as_deref(), Some("Port team"));
    press_settled(cx, "enter");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/team"));
    assert!(!is_shown(cx, "Switch port"));
}

#[gpui::test]
fn the_lines_around_a_heading_with_a_menu_are_read(cx: &mut TestAppContext) {
    let cx = mount_in_root(
        cx,
        heading_menu(|heading| heading.superheading("Suite").subheading("Port team")),
    );
    let read: BTreeSet<String> = nodes_with_role(cx, "Label")
        .iter()
        .map(|text| text["value"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(
        read,
        ["Harbor", "Port team", "Suite"].map(str::to_owned).into()
    );
}

/// The rows of a `NavHeadingMenu`, in a heading of each navigation, noting
/// each pick.
fn nav_heading_menu(
    in_side_nav: bool,
    picked: &Rc<RefCell<Vec<&'static str>>>,
) -> impl Fn() -> AnyElement + 'static {
    let picked = picked.clone();
    move || {
        let row = |label: &'static str| {
            let picked = picked.clone();
            NavHeadingMenuItem::new(label).on_click(move |_, _, _| picked.borrow_mut().push(label))
        };
        let menu = NavHeadingMenu::new("ports")
            .item(row("Closed port").disabled(true))
            .item(row("North port"))
            .child(Divider::horizontal())
            .item(row("South port").disabled(true))
            .item(row("Pin ports").close_on_select(false))
            .item(row("Port map").href("https://example.com/map"));
        if in_side_nav {
            div()
                .h(px(400.0))
                .flex()
                .child(
                    SideNav::new("nav").header(SideNavHeading::new("heading", "Harbor").menu(menu)),
                )
                .into_any_element()
        } else {
            TopNav::new("nav")
                .heading(TopNavHeading::new("heading").heading("Harbor").menu(menu))
                .into_any_element()
        }
    }
}

#[gpui::test]
fn a_nav_heading_menu_is_walked_by_keys_and_closes_on_a_pick(cx: &mut TestAppContext) {
    for in_side_nav in [false, true] {
        let picked = Rc::new(RefCell::new(Vec::new()));
        let cx = mount_in_root(cx, nav_heading_menu(in_side_nav, &picked));
        cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
        activate(cx);
        press_settled(cx, "tab");
        let focused = |cx: &mut VisualTestContext| focused_of(cx, Role::MenuItem);
        press_settled(cx, "enter");
        assert_eq!(
            focused(cx).as_deref(),
            Some("North port"),
            "the first enabled row"
        );

        for (key, row) in [
            ("down", "South port"),
            ("down", "Pin ports"),
            ("end", "Port map"),
            ("down", "Closed port"),
            ("up", "Port map"),
            ("home", "Closed port"),
        ] {
            press_settled(cx, key);
            assert_eq!(focused(cx).as_deref(), Some(row), "after {key}");
        }

        press_settled(cx, "enter");
        assert!(picked.borrow().is_empty(), "a disabled row stays inert");
        press_settled(cx, "p");
        assert_eq!(focused(cx).as_deref(), Some("Pin ports"));
        press_settled(cx, "enter");
        assert_eq!(*picked.borrow(), ["Pin ports"]);
        assert!(is_shown(cx, "Pin ports"), "it asks to stay open");
        press_settled(cx, "end");
        press_settled(cx, "space");
        assert_eq!(*picked.borrow(), ["Pin ports", "Port map"]);
        assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/map"));
        assert!(!is_shown(cx, "Port map"), "a pick closes the menu");
        assert_eq!(
            focused_of(cx, Role::Button).as_deref(),
            Some(HEADING_MENU),
            "and gives focus back"
        );

        press_settled(cx, "enter");
        click_label(cx, "North port");
        assert_eq!(picked.borrow().last(), Some(&"North port"));
        assert!(!is_shown(cx, "North port"), "so does a press");
    }
}

#[gpui::test]
fn a_nav_heading_menu_is_one_menu_to_screen_readers(cx: &mut TestAppContext) {
    let picked = Rc::default();
    let cx = mount_in_root(cx, nav_heading_menu(false, &picked));
    cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
    activate(cx);
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert_eq!(nodes_with_role(cx, "Menu").len(), 1);
    assert_eq!(nodes_with_role(cx, "MenuItem").len(), 5);

    let cx = mount(cx, || {
        NavHeadingMenu::new("alone")
            .item(NavHeadingMenuItem::new("North port"))
            .into_any_element()
    });
    assert_eq!(nodes_with_role(cx, "Menu").len(), 1);
}

#[gpui::test]
fn a_script_address_is_not_opened(cx: &mut TestAppContext) {
    const SCRIPT: &str = "javascript:alert(1)";
    let clicks = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let clicks = clicks.clone();
        move || {
            let count = clicks.clone();
            div()
                .flex()
                .flex_col()
                .child(
                    Button::new("button", "Button")
                        .href(SCRIPT)
                        .on_click(move |_, _, _| count.set(count.get() + 1)),
                )
                .child(Link::new("link", "Link").href(SCRIPT))
                .child(SideNavItem::new("item", "Item").href(SCRIPT))
                .child(Markdown::new("markdown", format!("[Text]({SCRIPT})")))
                .into_any_element()
        }
    });
    activate(cx);
    for label in ["Button", "Link", "Item", "Text"] {
        // A Markdown may leave out a link it cannot open.
        let shown = cx.update(|window, _| window.try_find_by_label(label).is_some());
        if shown {
            click_label(cx, label);
        }
        assert_eq!(cx.opened_url(), None, "{label}");
    }
    assert_eq!(clicks.get(), 1, "the app still hears of the press");
}

/// A side navigation whose heading, a link too, opens a menu.
fn side_heading_menu(collapsed: bool, linked: bool) -> impl Fn() -> AnyElement + 'static {
    move || {
        let heading = SideNavHeading::new("heading", "Harbor")
            .icon(gpui_asterism::Icon::new(gpui_asterism::IconName::Info))
            .header_end_content(Button::new("end", "End"))
            .menu(Button::new("switch", "Switch port"))
            .when(linked, |heading| {
                heading.heading_href("https://example.com/harbor")
            });
        div()
            .h(px(400.0))
            .flex()
            .child(
                SideNav::new("nav")
                    .collapsed(collapsed)
                    .header(heading)
                    .child(SideNavItem::new("home", "Home").icon_named("info")),
            )
            .into_any_element()
    }
}

#[gpui::test]
fn a_side_nav_heading_opens_its_menu_on_hover(cx: &mut TestAppContext) {
    for collapsed in [false, true] {
        let cx = mount_in_root(cx, side_heading_menu(collapsed, false));
        cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
        activate(cx);
        let trigger = if collapsed { "Harbor" } else { HEADING_MENU };
        let (x, y) = center_of(cx, trigger);
        let away = (700.0, 500.0);
        if collapsed {
            let button = cx.update(|window, _| window.find_by_label(trigger).bounds());
            assert_eq!(button.size.width, px(32.0), "it fills the rail");
        }

        hover(cx, x, y);
        wait(cx, 100);
        // Drawing again takes the pointer to the test window's corner.
        assert!(!is_shown(cx, "Switch port"), "{trigger}: not at once");
        hover(cx, x, y);
        wait(cx, 200);
        settle(cx);
        assert!(is_shown(cx, "Switch port"), "{trigger}");
        let (menu_x, menu_y) = center_of(cx, "Switch port");
        hover(cx, menu_x, menu_y);
        wait(cx, 1000);
        assert!(is_shown(cx, "Switch port"), "{trigger}: from the menu");
        hover(cx, away.0, away.1);
        wait(cx, 250);
        assert!(!is_shown(cx, "Switch port"), "{trigger}: once it leaves");

        // A press soon after a hover opened it keeps it open.
        wait(cx, 300);
        hover(cx, x, y);
        wait(cx, 200);
        settle(cx);
        click(cx, x, y);
        settle(cx);
        assert!(is_shown(cx, "Switch port"), "{trigger}: the press confirms");
        assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Switch port"));
        hover(cx, away.0, away.1);
        wait(cx, 1000);
        assert!(is_shown(cx, "Switch port"), "{trigger}: pinned");
        press_settled(cx, "escape");
        assert!(!is_shown(cx, "Switch port"));
        assert_eq!(
            focused_of(cx, Role::Button).as_deref(),
            Some(trigger),
            "Escape gives focus back"
        );
    }
}

#[gpui::test]
fn links_in_a_side_nav_heading_do_not_open_its_menu(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, side_heading_menu(false, true));
    cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
    activate(cx);
    let (menu_x, menu_y) = center_of(cx, HEADING_MENU);
    let (end_x, end_y) = center_of(cx, "End");
    // The heading's text is a link, after its icon and before the chevron.
    let link = (menu_x - 24.0, menu_y);
    for (x, y) in [link, (end_x, end_y)] {
        hover(cx, x, y);
        wait(cx, 1000);
        assert!(!is_shown(cx, "Switch port"), "at {x}");
        click(cx, x, y);
        settle(cx);
        assert!(!is_shown(cx, "Switch port"), "a press at {x}");
    }
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/harbor")
    );

    // From the menu's button onto a link, the pointer leaves the trigger.
    hover(cx, menu_x, menu_y);
    wait(cx, 100);
    hover(cx, link.0, link.1);
    wait(cx, 1000);
    assert!(!is_shown(cx, "Switch port"));
    hover(cx, menu_x, menu_y);
    wait(cx, 200);
    settle(cx);
    assert!(is_shown(cx, "Switch port"));
}

/// A bar with a "Products" menu, a "Services" mega menu and an "After" item.
/// `presses` counts what is picked, and `changes` each opening and closing
/// of the mega menu.
fn nav_menus(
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

type NavMenus<'a> = (
    &'a mut VisualTestContext,
    Rc<Cell<usize>>,
    Rc<RefCell<Vec<bool>>>,
);

fn mount_nav_menus(cx: &mut TestAppContext) -> NavMenus<'_> {
    let presses = Rc::new(Cell::new(0));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let nav = nav_menus(&presses, &changes);
    let cx = mount_in_root(cx, move || nav().into_any_element());
    cx.simulate_resize(gpui_asterism::size(px(900.0), px(600.0)));
    activate(cx);
    // Activating the window puts the test pointer back at its corner after
    // the first move.
    hover(cx, NAV_AWAY.0, NAV_AWAY.1);
    cx.run_until_parked();
    (cx, presses, changes)
}

/// Out of reach of the bar and its menus.
const NAV_AWAY: (f32, f32) = (800.0, 550.0);

/// Moves the pointer onto a menu's trigger and keeps it there for `ms`.
fn rest_on(cx: &mut VisualTestContext, (x, y): (f32, f32), ms: u64) {
    hover(cx, x, y);
    // The menu's delay counts from here, not from when the clock has moved.
    cx.run_until_parked();
    wait(cx, ms);
}

#[gpui::test]
fn top_nav_menus_open_and_close_with_the_pointer_after_their_delays(cx: &mut TestAppContext) {
    let (cx, _, changes) = mount_nav_menus(cx);
    for (trigger, item, hide) in [
        ("Products", "Analytics", 200),
        ("Services", "Pilotage", 250),
    ] {
        let at = center_of(cx, trigger);
        rest_on(cx, at, 100);
        assert!(!is_shown(cx, item), "{trigger} waits");
        // A pointer passing by opens nothing.
        hover(cx, NAV_AWAY.0, NAV_AWAY.1);
        wait(cx, 1000);
        assert!(!is_shown(cx, item), "{trigger} was only passed over");

        rest_on(cx, at, 160);
        assert!(is_shown(cx, item), "{trigger} opens");
        // It stays open under the pointer, and closes a while after it
        // leaves.
        let (item_x, item_y) = center_of(cx, item);
        hover(cx, item_x, item_y);
        wait(cx, 1000);
        assert!(is_shown(cx, item));
        hover(cx, NAV_AWAY.0, NAV_AWAY.1);
        wait(cx, hide - 20);
        assert!(is_shown(cx, item), "{trigger} does not close at once");
        wait(cx, 40);
        assert!(!is_shown(cx, item), "{trigger} closes");
        wait(cx, 300);
    }
    assert_eq!(*changes.borrow(), [true, false]);
}

#[gpui::test]
fn a_pointer_on_its_way_to_a_top_nav_menu_keeps_it_open(cx: &mut TestAppContext) {
    let (cx, _, _) = mount_nav_menus(cx);
    let (x, y) = center_of(cx, "Products");
    rest_on(cx, (x, y), 160);
    assert!(is_shown(cx, "Keep"));
    let trigger = cx.update(|window, _| window.find_by_label("Products").bounds());
    // Out of the trigger's bottom edge, into the gap above the menu.
    let gap = f32::from(trigger.bottom());
    hover(cx, x, gap + 1.0);
    hover(cx, x + 1.0, gap + 2.0);
    wait(cx, 1000);
    assert!(is_shown(cx, "Keep"), "it is heading for the menu");
    hover(cx, NAV_AWAY.0, NAV_AWAY.1);
    wait(cx, 250);
    assert!(!is_shown(cx, "Keep"));
}

#[gpui::test]
fn a_top_nav_menu_moves_between_its_items_by_keyboard(cx: &mut TestAppContext) {
    let (cx, presses, _) = mount_nav_menus(cx);
    let item = |cx: &mut VisualTestContext| focused_of(cx, Role::MenuItem);
    press_settled(cx, "tab");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Products"));
    press_settled(cx, "enter");
    assert_eq!(item(cx).as_deref(), Some("Analytics"));
    for (key, focused) in [
        ("down", "Messaging"),
        ("down", "Keep"),
        ("down", "Analytics"),
        ("up", "Keep"),
        ("home", "Analytics"),
        ("end", "Keep"),
        ("m", "Messaging"),
    ] {
        press_settled(cx, key);
        assert_eq!(item(cx).as_deref(), Some(focused), "{key}");
    }

    // A pick closes the menu and gives focus back, unless its item says not
    // to.
    press_settled(cx, "enter");
    assert_eq!(presses.get(), 1);
    assert!(!is_shown(cx, "Messaging"));
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Products"));
    press_settled(cx, "space");
    press_settled(cx, "end");
    press_settled(cx, "enter");
    assert_eq!(presses.get(), 11);
    assert!(is_shown(cx, "Keep"));
    press_settled(cx, "escape");
    assert!(!is_shown(cx, "Keep"));
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Products"));

    press_settled(cx, "enter");
    press_settled(cx, "enter");
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/analytics")
    );
    assert!(!is_shown(cx, "Analytics"));
}

#[gpui::test]
fn a_top_nav_mega_menu_moves_between_its_controls_by_keyboard(cx: &mut TestAppContext) {
    let (cx, presses, changes) = mount_nav_menus(cx);
    let link = |cx: &mut VisualTestContext| focused_of(cx, Role::Link);
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Services"));
    press_settled(cx, "enter");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Pilotage"));
    press_settled(cx, "down");
    assert_eq!(
        link(cx).as_deref(),
        Some("Repairs"),
        "past the item without an action"
    );
    press_settled(cx, "down");
    assert_eq!(link(cx).as_deref(), Some("Read on"));
    press_settled(cx, "down");
    assert_eq!(
        focused_of(cx, Role::Button).as_deref(),
        Some("Pilotage"),
        "around to the first, past the close button"
    );
    press_settled(cx, "end");
    assert_eq!(link(cx).as_deref(), Some("Read on"));
    press_settled(cx, "home");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Pilotage"));

    press_settled(cx, "enter");
    assert_eq!(presses.get(), 100);
    assert!(!is_shown(cx, "Pilotage"));
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Services"));
    press_settled(cx, "enter");
    press_settled(cx, "end");
    press_settled(cx, "enter");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/new"));
    assert!(!is_shown(cx, "Pilotage"), "the card's link closes it too");
    assert_eq!(*changes.borrow(), [true, false, true, false]);
}

#[gpui::test]
fn a_mega_menus_column_makes_room_for_its_longest_word(cx: &mut TestAppContext) {
    // The widths of the two items on the first row.
    let widths = |cx: &mut TestAppContext, own_text: bool| {
        let cx = mount_in_root(cx, move || {
            let menu = TopNavMegaMenu::new("ships", "Ships")
                .child(
                    TopNavMegaMenuItem::new("company", "Donaudampfschifffahrtsgesellschaft")
                        .on_click(|_, _, _| {}),
                )
                .child(TopNavMegaMenuItem::new("crew", "Crew").on_click(|_, _, _| {}))
                .children(own_text.then(|| {
                    div().child("Every ship on the river, by berth and by tide, for the season")
                }))
                .featured(TopNavMegaMenuFeaturedCard::new("card", "New"));
            TopNav::new("nav").child(menu).into_any_element()
        });
        cx.simulate_resize(gpui_asterism::size(px(900.0), px(600.0)));
        activate(cx);
        click_label(cx, "Ships");
        ["Donaudampfschifffahrtsgesellschaft", "Crew"].map(|item| {
            cx.update(|window, _| f32::from(window.find_by_label(item).bounds().size.width))
        })
    };
    let [company, crew] = widths(cx, false);
    assert!(company > crew + 10.0, "{company} beside {crew}");
    // GPUI's own text would take the panel's whole width.
    let [company, crew] = widths(cx, true);
    assert!((company - crew).abs() < 1.0, "{company} beside {crew}");
}

#[gpui::test]
fn a_mouse_pick_leaves_a_top_nav_menu_open(cx: &mut TestAppContext) {
    let (cx, presses, _) = mount_nav_menus(cx);
    for (trigger, item, count) in [("Products", "Messaging", 1), ("Services", "Pilotage", 101)] {
        click_label(cx, trigger);
        assert!(is_shown(cx, item), "a press opens {trigger} at once");
        click_label(cx, item);
        assert_eq!(presses.get(), count);
        assert!(is_shown(cx, item));
    }
    click(cx, NAV_AWAY.0, NAV_AWAY.1);
    assert!(!is_shown(cx, "Pilotage"), "a press outside closes it");
}

#[gpui::test]
fn opening_a_top_nav_menu_closes_the_one_before(cx: &mut TestAppContext) {
    let (cx, _, changes) = mount_nav_menus(cx);
    let services = center_of(cx, "Services");
    let products = center_of(cx, "Products");
    click_label(cx, "Products");
    hover(cx, NAV_AWAY.0, NAV_AWAY.1);
    wait(cx, 1000);
    assert!(is_shown(cx, "Analytics"), "a press opened it for good");
    rest_on(cx, services, 160);
    assert!(is_shown(cx, "Pilotage"));
    assert!(!is_shown(cx, "Analytics"));
    // A menu that has just closed ignores the pointer for a moment.
    wait(cx, 300);
    rest_on(cx, products, 160);
    assert!(is_shown(cx, "Analytics"));
    assert!(!is_shown(cx, "Pilotage"));
    assert_eq!(*changes.borrow(), [true, false]);
}

#[gpui::test]
fn top_nav_menus_fold_in_a_narrow_shells_drawer(cx: &mut TestAppContext) {
    let presses = Rc::new(Cell::new(0));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let nav = nav_menus(&presses, &changes);
    let cx = mount_in_root(cx, move || {
        let nav = nav.clone();
        AppShell::new("shell")
            .top_nav(move |_, _| nav())
            .into_any_element()
    });
    cx.simulate_resize(gpui_asterism::size(px(500.0), px(600.0)));
    activate(cx);
    assert!(!is_shown(cx, "Products"), "the bar has no menus");
    for (menu, item, count) in [("Products", "Messaging", 1), ("Services", "Pilotage", 101)] {
        click_label(cx, "Open navigation");
        wait(cx, 1000);
        assert!(is_shown(cx, menu) && !is_shown(cx, item));
        let (x, y) = center_of(cx, menu);
        hover(cx, x, y);
        wait(cx, 1000);
        assert!(!is_shown(cx, item), "hovering {menu} unfolds nothing");
        click_label(cx, menu);
        wait(cx, 1000);
        assert!(is_shown(cx, item), "{menu} unfolds");
        let expanded = cx.update(|window, _| window.find_by_label(menu).expanded());
        assert_eq!(expanded, Some(true));
        click_label(cx, item);
        assert_eq!(presses.get(), count);
        wait(cx, 1000);
        assert!(!is_shown(cx, menu), "a pick closes the drawer");
    }
    assert!(changes.borrow().is_empty(), "folding is no opening");
}

#[gpui::test]
fn a_breadcrumb_in_a_shells_drawer_closes_it(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        AppShell::new("shell")
            .side_nav(|_, _| {
                SideNav::new("nav").child(
                    Breadcrumbs::new("trail")
                        .child(BreadcrumbItem::new("fleet", "Fleet").href("https://example.com"))
                        .child(BreadcrumbItem::new("tugs", "Tugs").current(true)),
                )
            })
            .into_any_element()
    });
    cx.simulate_resize(gpui_asterism::size(px(500.0), px(600.0)));
    activate(cx);
    click_label(cx, "Open navigation");
    wait(cx, 1000);
    assert!(is_shown(cx, "Fleet"));
    click_label(cx, "Fleet");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com"));
    wait(cx, 1000);
    assert!(!is_shown(cx, "Fleet"));
}

#[gpui::test]
fn a_narrow_shell_puts_both_navigations_in_one_drawer(cx: &mut TestAppContext) {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let with_items = Rc::new(Cell::new(true));
    let cx = mount_in_root(cx, {
        let (top, with_items) = (presses.clone(), with_items.clone());
        shell(&changes, &presses, move |shell| {
            let (top, with_items) = (top.clone(), with_items.get());
            shell
                .top_nav(move |_, _| {
                    let top = top.clone();
                    TopNav::new("top")
                        .title("Harbor")
                        .when(with_items, |nav| {
                            nav.child(
                                TopNavItem::new("ships", "Ships")
                                    .on_click(move |_, _, _| top.set(top.get() + 10)),
                            )
                        })
                        .end_content(Button::new("account", "Account"))
                })
                .has_mobile_nav(true)
        })
    });
    cx.simulate_resize(gpui_asterism::size(px(1000.0), px(600.0)));
    activate(cx);
    assert!(is_shown(cx, "Ships") && is_shown(cx, "Home"));
    assert!(!is_shown(cx, "Open navigation"));

    cx.simulate_resize(gpui_asterism::size(px(500.0), px(600.0)));
    assert!(is_shown(cx, "Account"), "the bar keeps its end content");
    assert!(!is_shown(cx, "Ships") && !is_shown(cx, "Home"));
    for (item, count) in [("Ships", 10), ("Home", 11)] {
        click_label(cx, "Open navigation");
        wait(cx, 1000);
        assert!(is_shown(cx, "Ships") && is_shown(cx, "Home"), "{item}");
        click_label(cx, item);
        assert_eq!(presses.get(), count);
        wait(cx, 1000);
        assert!(!is_shown(cx, item), "{item} closes the drawer");
    }
    assert_eq!(*changes.borrow(), [true, false, true, false]);

    // Without items of its own, the bar still opens the side navigation's.
    with_items.set(false);
    cx.update(|window, _| window.refresh());
    settle(cx);
    click_label(cx, "Open navigation");
    wait(cx, 1000);
    assert!(is_shown(cx, "Home"));
}

/// Where a tooltip's content painted in the last frame, if it showed.
type Shown = Rc<Cell<Option<gpui::Point<gpui::Pixels>>>>;

/// A tooltip whose content records where it paints.
fn tooltip(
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

fn button_tooltip() -> Tooltip {
    Tooltip::new("hint", Button::new("trigger", "Save"))
}

/// Where the tooltip's content shows, if it does. Like a popover, it shows
/// from the frame after it opens, so this draws twice.
fn tooltip_shown(cx: &mut VisualTestContext, shown: &Shown) -> Option<(f32, f32)> {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    shown.set(None);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    shown.get().map(|p| (f32::from(p.x), f32::from(p.y)))
}

fn hover(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// GPUI reports focus moves only in the active window, which a test window
/// is not until asked.
fn activate(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.activate_window();
        window.draw(cx).clear(cx);
    });
}

fn wait(cx: &mut VisualTestContext, ms: u64) {
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(ms));
    cx.run_until_parked();
}

/// Two texts with the same words, 40px apart, and one that fits.
#[gpui::test]
fn a_cut_text_shows_all_of_it_in_a_tooltip(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        let cut = || {
            let text = Text::new("Quarterly revenue report").max_lines(1);
            div().h(px(40.0)).child(text)
        };
        div()
            .pt(px(60.0))
            .w(px(100.0))
            .child(cut())
            .child(cut())
            .child(Text::new("Fits").max_lines(1))
            .into_any_element()
    });
    activate(cx);
    // The top of the highest one.
    let shown = |cx: &mut VisualTestContext| tooltip_surface(cx).map(|(_, top)| top);
    hover(cx, 20.0, 70.0);
    wait(cx, 150);
    assert_eq!(shown(cx), None, "after 200 ms");
    wait(cx, 100);
    let first = shown(cx).expect("the text is cut");
    assert!(first < 60.0, "above it: {first}");

    hover(cx, 20.0, 110.0);
    assert_eq!(shown(cx), None);
    wait(cx, 250);
    let second = shown(cx).expect("the other text is cut");
    assert!(
        (second - first - 40.0).abs() < 1.0,
        "on the hovered one alone: {second}"
    );
    press(cx, "escape");
    assert_eq!(shown(cx), None, "Escape hides it");
    hover(cx, 22.0, 110.0);
    wait(cx, 250);
    assert_eq!(shown(cx), None, "until the pointer comes again");
    hover(cx, 20.0, 145.0);
    wait(cx, 250);
    assert_eq!(shown(cx), None, "all of this one shows");

    hover(cx, 20.0, 110.0);
    wait(cx, 250);
    let (x, y) = (20.0, shown(cx).unwrap() + 4.0);
    hover(cx, x, y);
    wait(cx, 250);
    assert!(shown(cx).is_some(), "the pointer is over the tooltip");
    hover(cx, 200.0, 200.0);
    assert!(shown(cx).is_some());
    wait(cx, 150);
    assert_eq!(shown(cx), None, "the pointer left");
}

#[gpui::test]
fn a_tooltip_can_ignore_focus(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        Tooltip::new("tip", Button::new("go", "Go"))
            .content("Helpful tooltip text")
            .focus_trigger(gpui_asterism::TooltipFocusTrigger::Never)
            .into_any_element()
    });
    activate(cx);
    press(cx, "tab");
    wait(cx, 250);
    assert!(
        tooltip_surface(cx).is_none(),
        "keyboard focus does not open it"
    );
    hover(cx, 10.0, 10.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "hover still does");
}
#[gpui::test]
fn tooltip_shows_after_the_pointer_rests_and_hides_when_it_leaves(cx: &mut TestAppContext) {
    let shown = Shown::default();
    let cx = mount(cx, tooltip(&shown, button_tooltip, |tooltip| tooltip));
    assert!(tooltip_shown(cx, &shown).is_none());

    hover(cx, 10.0, 10.0);
    wait(cx, 100);
    assert!(
        tooltip_shown(cx, &shown).is_none(),
        "it waits for the delay"
    );
    wait(cx, 150);
    assert!(tooltip_shown(cx, &shown).is_some(), "200 ms on, it shows");

    hover(cx, 290.0, 290.0);
    wait(cx, 50);
    assert!(
        tooltip_shown(cx, &shown).is_some(),
        "the pointer has a moment to reach the tooltip"
    );
    wait(cx, 100);
    assert!(tooltip_shown(cx, &shown).is_none(), "then it hides");
}

#[gpui::test]
fn tooltip_stays_while_the_pointer_is_over_it(cx: &mut TestAppContext) {
    let shown = Shown::default();
    let cx = mount(cx, tooltip(&shown, button_tooltip, |tooltip| tooltip));
    hover(cx, 10.0, 10.0);
    wait(cx, 250);
    let (x, y) = tooltip_shown(cx, &shown).expect("shown");

    hover(cx, x, y);
    wait(cx, 500);
    assert!(tooltip_shown(cx, &shown).is_some());

    hover(cx, 290.0, 290.0);
    wait(cx, 150);
    assert!(tooltip_shown(cx, &shown).is_none());
}

#[gpui::test]
fn a_hover_card_waits_longer_stays_for_the_pointer_and_survives_a_press(cx: &mut TestAppContext) {
    let shown = Shown::default();
    let cx = mount(cx, {
        let shown = shown.clone();
        move || {
            let shown = shown.clone();
            HoverCard::new("card", Button::new("trigger", "Profile"))
                .content(
                    div().size(px(40.0)).child(
                        gpui_asterism::canvas(
                            move |bounds, _, _| shown.set(Some(bounds.center())),
                            |_, _, _, _| {},
                        )
                        .size_full(),
                    ),
                )
                .into_any_element()
        }
    });
    hover(cx, 10.0, 10.0);
    wait(cx, 250);
    assert!(
        tooltip_shown(cx, &shown).is_none(),
        "a card waits 300 ms, longer than a tooltip"
    );
    wait(cx, 100);
    let (x, y) = tooltip_shown(cx, &shown).expect("shown after the delay");

    click(cx, 10.0, 10.0);
    assert!(
        tooltip_shown(cx, &shown).is_some(),
        "pressing the trigger leaves it open"
    );

    hover(cx, x, y);
    wait(cx, 500);
    assert!(
        tooltip_shown(cx, &shown).is_some(),
        "it stays while the pointer is on the card"
    );

    hover(cx, 290.0, 290.0);
    wait(cx, 150);
    assert!(
        tooltip_shown(cx, &shown).is_some(),
        "the pointer has 200 ms to come back"
    );
    wait(cx, 100);
    assert!(tooltip_shown(cx, &shown).is_none(), "then it hides");

    // Escape while the pointer is on the card, which then hears nothing of
    // the pointer leaving it.
    hover(cx, 10.0, 10.0);
    wait(cx, 350);
    let (x, y) = tooltip_shown(cx, &shown).expect("shown again");
    hover(cx, x, y);
    press(cx, "escape");
    assert!(tooltip_shown(cx, &shown).is_none(), "Escape hides it");
    hover(cx, 10.0, 10.0);
    wait(cx, 350);
    assert!(tooltip_shown(cx, &shown).is_some());
    hover(cx, 290.0, 290.0);
    wait(cx, 250);
    assert!(tooltip_shown(cx, &shown).is_none(), "and it hides again");
}

#[gpui::test]
fn pressing_the_trigger_hides_its_tooltip(cx: &mut TestAppContext) {
    let shown = Shown::default();
    let clicks = Rc::new(Cell::new(0));
    let cx = mount(
        cx,
        tooltip(
            &shown,
            {
                let clicks = clicks.clone();
                move || {
                    let clicks = clicks.clone();
                    Tooltip::new(
                        "hint",
                        Button::new("trigger", "Save")
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                    )
                }
            },
            |tooltip| tooltip,
        ),
    );
    hover(cx, 10.0, 10.0);
    wait(cx, 250);
    assert!(tooltip_shown(cx, &shown).is_some());

    click(cx, 10.0, 10.0);
    assert_eq!(clicks.get(), 1, "the trigger still takes the click");
    assert!(tooltip_shown(cx, &shown).is_none());
}

#[gpui::test]
fn text_tooltip_shows_on_keyboard_focus_and_takes_escape(cx: &mut TestAppContext) {
    let shown = Shown::default();
    let escapes = Rc::new(Cell::new(0));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let build = tooltip(&shown, || Tooltip::text("hint", "Latency"), {
        let changes = changes.clone();
        move |tooltip| {
            let changes = changes.clone();
            tooltip.on_open_change(move |open, _, _| changes.borrow_mut().push(*open))
        }
    });
    let cx = mount_in_root(cx, {
        let escapes = escapes.clone();
        move || {
            let escapes = escapes.clone();
            div()
                .on_key_down(move |event, _, _| {
                    if event.keystroke.key == "escape" {
                        escapes.set(escapes.get() + 1);
                    }
                })
                .child(build())
                .into_any_element()
        }
    });

    activate(cx);
    press(cx, "tab");
    assert!(
        tooltip_shown(cx, &shown).is_some(),
        "Tab focuses the text and shows its tooltip at once"
    );
    press(cx, "escape");
    assert!(tooltip_shown(cx, &shown).is_none(), "Escape hides it");
    assert_eq!(escapes.get(), 0, "and goes no further");
    press(cx, "escape");
    assert_eq!(escapes.get(), 1, "a hidden tooltip lets Escape through");
    assert_eq!(*changes.borrow(), [true, false]);
}

#[gpui::test]
fn tooltip_ignores_focus_from_a_click(cx: &mut TestAppContext) {
    let shown = Shown::default();
    let cx = mount(
        cx,
        tooltip(
            &shown,
            || Tooltip::text("hint", "Latency"),
            |tooltip| tooltip,
        ),
    );
    activate(cx);
    click(cx, 10.0, 10.0);
    assert!(cx.update(|window, cx| window.focused(cx).is_some()));
    assert!(
        tooltip_shown(cx, &shown).is_none(),
        "focus that is not visible shows nothing"
    );
}

#[gpui::test]
fn controlled_tooltip_reports_requests(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let shown = Shown::default();
    let cx = mount_in_root(
        cx,
        tooltip(&shown, || Tooltip::text("hint", "Latency"), {
            let (open, requests) = (open.clone(), requests.clone());
            move |tooltip| {
                let requests = requests.clone();
                tooltip
                    .open(open.get())
                    .on_open_change(move |next, _, _| requests.borrow_mut().push(*next))
            }
        }),
    );

    activate(cx);
    press(cx, "tab");
    assert_eq!(*requests.borrow(), [true]);
    assert!(
        tooltip_shown(cx, &shown).is_none(),
        "it shows what `open` says"
    );

    open.set(true);
    assert!(tooltip_shown(cx, &shown).is_some());
    press(cx, "escape");
    assert_eq!(*requests.borrow(), [true, false]);
    assert!(tooltip_shown(cx, &shown).is_some());

    hover(cx, 290.0, 290.0);
    wait(cx, 500);
    assert!(
        tooltip_shown(cx, &shown).is_some(),
        "leaving changes nothing"
    );
}

#[gpui::test]
fn disabled_tooltip_does_not_open(cx: &mut TestAppContext) {
    let shown = Shown::default();
    let cx = mount(
        cx,
        tooltip(&shown, button_tooltip, |tooltip| tooltip.enabled(false)),
    );
    hover(cx, 10.0, 10.0);
    wait(cx, 500);
    assert!(tooltip_shown(cx, &shown).is_none());
}

#[gpui::test]
fn list_rows_click_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let picks = Rc::new(RefCell::new(Vec::<&str>::new()));
    let cx = mount(cx, {
        let picks = picks.clone();
        move || {
            let row = |id: &'static str| {
                let picks = picks.clone();
                ListItem::new(id, id).on_click(move |_, _, _| picks.borrow_mut().push(id))
            };
            List::new("rows")
                .item(row("a"))
                .item(row("b").disabled(true))
                .item(ListItem::new("static", "Not interactive"))
                .into_any_element()
        }
    });

    click(cx, 20.0, 10.0);
    assert_eq!(*picks.borrow(), ["a"]);
    // The disabled row, second, reports nothing.
    click(cx, 20.0, 50.0);
    assert_eq!(*picks.borrow(), ["a"]);

    // The clickable row is a tab stop that Enter and Space press.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "enter");
    press(cx, "space");
    assert_eq!(*picks.borrow(), ["a", "a", "a"]);
}

/// What the window shows: the bounds and colors of the boxes and glyphs
/// inside its clip.
fn shown(cx: &mut VisualTestContext) -> Vec<String> {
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
fn scrolled(handle: &ScrollHandle, rows: impl IntoElement) -> AnyElement {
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
fn assert_virtual_rows_match(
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

#[gpui::test]
fn virtual_list_rows_look_like_the_others(cx: &mut TestAppContext) {
    let build: [fn(List) -> List; 4] = [
        |list| list,
        |list| list.dividers(true).density(ListDensity::Compact),
        |list| list.list_style(ListStyle::Decimal).start(-3),
        |list| list.header("Rows").list_style(ListStyle::Disc).gap(px(3.0)),
    ];
    let row = |i: usize| {
        ListItem::new(i, format!("Row {i}"))
            .description("Described")
            // Tests paint no text: a box of its own width tells a row.
            .start_content(div().w(px(i as f32)).h(px(8.0)).bg(gpui::red()))
            .selected(i % 5 == 3)
            .on_click(|_, _, _| {})
    };
    let handle = ScrollHandle::new();
    let (style, is_virtual) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(false)));
    let cx = mount(cx, {
        let (handle, style, is_virtual) = (handle.clone(), style.clone(), is_virtual.clone());
        move || {
            let list = List::new("rows");
            let list = if is_virtual.get() {
                list.virtual_items(120, move |i, _, _| row(i))
            } else {
                list.items((0..120).map(row))
            };
            scrolled(&handle, build[style.get()](list))
        }
    });
    for i in 0..build.len() {
        style.set(i);
        assert_virtual_rows_match(&format!("style {i}"), cx, &handle, &is_virtual);
    }
}

#[gpui::test]
fn a_virtual_list_builds_the_rows_in_view_and_the_focused_one(cx: &mut TestAppContext) {
    let (handle, built) = (ScrollHandle::new(), Rc::new(RefCell::new(BTreeSet::new())));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (handle, built, picks) = (handle.clone(), built.clone(), picks.clone());
        move || {
            let (built, picks) = (built.clone(), picks.clone());
            let list = List::new("rows").virtual_items(10_000, move |i, _, _| {
                built.borrow_mut().insert(i);
                let picks = picks.clone();
                ListItem::new(i, format!("Row {i}"))
                    .on_click(move |_, _, _| picks.borrow_mut().push(i))
            });
            scrolled(&handle, list)
        }
    });
    let frame = |cx: &mut VisualTestContext| {
        built.borrow_mut().clear();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        built.borrow().iter().copied().collect::<Vec<_>>()
    };
    let rows = frame(cx);
    assert_eq!(rows[0], 0);
    assert!(rows.len() < 12, "{rows:?}");

    // Tab goes through rows past the view, which follows.
    for _ in 0..30 {
        press(cx, "tab");
    }
    press(cx, "enter");
    assert_eq!(*picks.borrow(), [29]);
    assert!(handle.offset().y < px(0.0), "the view followed the focus");

    // The focused row stays, and works, however far it is scrolled.
    handle.set_offset(point(px(0.0), px(-100_000.0)));
    let rows = frame(cx);
    // The first row is built to measure the others by.
    assert_eq!(rows[..2], [0, 29]);
    assert!(rows[2] > 1000 && rows.len() < 20, "{rows:?}");
    press(cx, "enter");
    assert_eq!(*picks.borrow(), [29, 29]);

    // A click reaches the row under the pointer, and takes the focus.
    handle.set_offset(point(px(0.0), px(-100_000.0)));
    frame(cx);
    click(cx, 50.0, 100.0);
    let clicked = *picks.borrow().last().unwrap();
    assert!(clicked > 1000);
    let rows = frame(cx);
    assert!(!rows.contains(&29), "{rows:?}");
}

#[gpui::test]
fn a_reorderable_list_builds_all_its_virtual_rows(cx: &mut TestAppContext) {
    let moves = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let moves = moves.clone();
        move || {
            let moves = moves.clone();
            List::new("rows")
                .reorderable(Reorderable::new(move |step, _, _| {
                    moves.borrow_mut().push((step.key.clone(), step.to));
                }))
                .virtual_items(3, |i, _, _| {
                    ListItem::new(i, format!("Row {i}")).item_key(format!("key-{i}"))
                })
                .into_any_element()
        }
    });
    // The first row's handle, in reorder mode, moves it down.
    press(cx, "tab");
    press(cx, "enter");
    press(cx, "down");
    assert_eq!(*moves.borrow(), [("key-0".into(), 1)]);
}

/// A reorderable list of `order`'s rows, 240 wide, which applies each move
/// it reports.
fn mount_groceries<'a>(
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
const HANDLE_X: f32 = 226.0;
fn row_center(index: usize) -> f32 {
    18.0 + 36.0 * index as f32
}

#[gpui::test]
fn list_rows_move_in_reorder_mode(cx: &mut TestAppContext) {
    let order = Rc::new(RefCell::new(vec!["milk", "eggs", "bread"]));
    let cx = mount_groceries(cx, &order);
    activate(cx);

    // Tab reaches the first row's handle; arrows do nothing until Enter
    // turns reorder mode on.
    cx.update(|window, cx| window.focus_next(cx));
    press(cx, "down");
    assert_eq!(*order.borrow(), ["milk", "eggs", "bread"]);
    press(cx, "enter");
    press(cx, "down");
    assert_eq!(*order.borrow(), ["eggs", "milk", "bread"]);
    press(cx, "down");
    assert_eq!(*order.borrow(), ["eggs", "bread", "milk"]);
    // Past the end there is nowhere to go.
    press(cx, "down");
    assert_eq!(*order.borrow(), ["eggs", "bread", "milk"]);
    press(cx, "up");
    assert_eq!(*order.borrow(), ["eggs", "milk", "bread"]);

    // Escape ends the mode; the arrows stop moving the row.
    press(cx, "escape");
    press(cx, "up");
    assert_eq!(*order.borrow(), ["eggs", "milk", "bread"]);

    // A click on a handle turns the mode on too.
    click(cx, HANDLE_X, row_center(2));
    press(cx, "up");
    assert_eq!(*order.borrow(), ["eggs", "bread", "milk"]);

    // The mode outlives the focus: another handle's arrows move nothing,
    // and back on the row's, they move it.
    press(cx, "tab");
    press(cx, "down");
    press(cx, "up");
    assert_eq!(*order.borrow(), ["eggs", "bread", "milk"]);
    press(cx, "shift-tab");
    press(cx, "down");
    assert_eq!(*order.borrow(), ["eggs", "milk", "bread"]);
}

#[gpui::test]
fn a_row_moved_in_reorder_mode_scrolls_into_view(cx: &mut TestAppContext) {
    let order = Rc::new(RefCell::new((0..12).collect::<Vec<usize>>()));
    let scroll = ScrollHandle::new();
    let cx = mount_in_root(cx, {
        let scroll = scroll.clone();
        move || {
            let moves = order.clone();
            let reorderable = Reorderable::new(move |step, window, _| {
                let mut rows = moves.borrow_mut();
                let row: usize = step.key.parse().unwrap();
                rows.retain(|r| *r != row);
                rows.insert(step.to, row);
                window.refresh();
            });
            let rows = order.borrow().clone();
            let rows = rows
                .into_iter()
                .map(|i| ListItem::new(i, format!("Row {i}")).item_key(i.to_string()));
            div()
                .id("area")
                .w(px(240.0))
                .h(px(180.0))
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .contain_scroll(&scroll)
                .child(List::new("rows").reorderable(reorderable).items(rows))
                .into_any_element()
        }
    });
    activate(cx);
    settle(cx);
    cx.update(|window, cx| window.focus_next(cx));
    press(cx, "enter");
    let step = |cx: &mut VisualTestContext, key: &str| {
        press(cx, key);
        settle(cx);
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            window.draw(cx).clear(cx);
        });
    };
    for _ in 0..3 {
        step(cx, "down");
    }
    assert_eq!(scroll.offset().y, px(0.0), "the fourth row shows whole");
    step(cx, "down");
    let fifth = scroll.offset().y;
    assert_eq!(fifth, px(-8.0), "just enough for the row");
    step(cx, "down");
    assert_eq!(scroll.offset().y, fifth - px(38.0), "a row and the gap");
    for _ in 0..5 {
        step(cx, "up");
    }
    assert_eq!(scroll.offset().y, px(0.0));
}

#[gpui::test]
fn a_dropped_row_says_whether_the_app_moved_it(cx: &mut TestAppContext) {
    let accepts = Rc::new(Cell::new(false));
    let order = Rc::new(RefCell::new(vec!["milk", "eggs"]));
    let cx = mount_in_root(cx, {
        let accepts = accepts.clone();
        move || {
            let (accepts, moves) = (accepts.clone(), order.clone());
            let reorderable = Reorderable::new(move |_, window, _| {
                if accepts.get() {
                    moves.borrow_mut().reverse();
                    window.refresh();
                }
            });
            let rows = order.borrow().clone().into_iter();
            div()
                .w(px(240.0))
                .child(
                    List::new("groceries")
                        .reorderable(reorderable)
                        .items(rows.map(|key| ListItem::new(key, key).item_key(key))),
                )
                .into_any_element()
        }
    });
    activate(cx);
    let at = |index: usize| point(px(HANDLE_X), px(row_center(index)));
    let drop = |cx: &mut VisualTestContext| {
        cx.simulate_mouse_down(at(0), MouseButton::Left, Modifiers::default());
        settle(cx);
        for to in [
            at(0) + point(px(0.0), px(8.0)),
            at(1) + point(px(0.0), px(6.0)),
        ] {
            cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
            settle(cx);
        }
        cx.simulate_mouse_up(at(1), MouseButton::Left, Modifiers::default());
        settle(cx);
        announced(cx).pop().map(|(text, _)| text)
    };
    let kept = "Reorder cancelled, back to position 1 of 2";
    assert_eq!(drop(cx).as_deref(), Some(kept));
    accepts.set(true);
    assert_eq!(drop(cx).as_deref(), Some("Dropped, position 2 of 2"));
}

#[gpui::test]
fn list_rows_tell_what_they_are_and_their_states(cx: &mut TestAppContext) {
    use gpui::accesskit::AriaCurrent;
    let cx = mount(cx, || {
        List::new("files")
            .item(ListItem::new("notes", "Notes").selected(true))
            .item(ListItem::new("old", "Old").disabled(true))
            .item(
                ListItem::new("photos", "Photos")
                    .selected(true)
                    .on_click(|_, _, _| {}),
            )
            .into_any_element()
    });
    for name in ["Notes", "Photos"] {
        let current = written_node(cx, name).aria_current();
        assert_eq!(current, Some(AriaCurrent::True), "{name}");
    }
    assert!(written_node(cx, "Old").is_disabled());
    assert_eq!(nodes_with_role(cx, "ListItem").len(), 3);
    assert_eq!(nodes_with_role(cx, "Button").len(), 1);
}

#[gpui::test]
fn list_rows_drag_by_their_handle(cx: &mut TestAppContext) {
    let order = Rc::new(RefCell::new(vec!["milk", "eggs", "bread"]));
    let cx = mount_groceries(cx, &order);
    let drag = |cx: &mut VisualTestContext, from: f32, to: f32| {
        let left = Some(MouseButton::Left);
        cx.simulate_mouse_down(
            point(px(HANDLE_X), px(from)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.update(|window, cx| window.draw(cx).clear(cx));
        for y in [from + 2.0, from + (to - from) / 2.0, to] {
            cx.simulate_mouse_move(point(px(HANDLE_X), px(y)), left, Modifiers::default());
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    };
    let drop = |cx: &mut VisualTestContext, at: f32| {
        cx.simulate_mouse_up(
            point(px(HANDLE_X), px(at)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.update(|window, cx| window.draw(cx).clear(cx));
    };

    // The first row, dragged past the last row's center, lands last.
    drag(cx, row_center(0), row_center(2) + 6.0);
    assert_eq!(
        *order.borrow(),
        ["milk", "eggs", "bread"],
        "nothing moves before the drop"
    );
    drop(cx, row_center(2) + 6.0);
    assert_eq!(*order.borrow(), ["eggs", "bread", "milk"]);

    // Escape cancels a drag: the drop then moves nothing.
    drag(cx, row_center(2), row_center(0));
    press(cx, "escape");
    drop(cx, row_center(0));
    assert_eq!(*order.borrow(), ["eggs", "bread", "milk"]);

    // A drag does not turn reorder mode on.
    drag(cx, row_center(1), row_center(0) - 6.0);
    drop(cx, row_center(0) - 6.0);
    assert_eq!(*order.borrow(), ["bread", "eggs", "milk"]);
    press(cx, "down");
    assert_eq!(*order.borrow(), ["bread", "eggs", "milk"]);
}

#[gpui::test]
fn a_dragged_list_row_scrolls_the_container_near_its_edges(cx: &mut TestAppContext) {
    let moves = Rc::new(RefCell::new(Vec::new()));
    let scroll = ScrollHandle::new();
    let cx = mount_in_root(cx, {
        let (moves, scroll) = (moves.clone(), scroll.clone());
        move || {
            let moves = moves.clone();
            let rows = List::new("rows")
                .reorderable(Reorderable::new(move |step, _, _| {
                    moves.borrow_mut().push((step.key.clone(), step.to));
                }))
                .items(
                    (0..20)
                        .map(|i| ListItem::new(i, format!("Row {i}")).item_key(format!("key-{i}"))),
                );
            div()
                .id("area")
                .w(px(240.0))
                .h(px(180.0))
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .contain_scroll(&scroll)
                .child(rows)
                .into_any_element()
        }
    });
    activate(cx);
    settle(cx);
    let at = |y: f32| point(px(HANDLE_X), px(y));
    let left = Some(MouseButton::Left);
    let frames = |cx: &mut VisualTestContext, count: usize| {
        for _ in 0..count {
            cx.executor().advance_clock(Duration::from_millis(20));
            cx.update(|window, cx| {
                window.simulate_next_frame(cx);
                window.draw(cx).clear(cx);
            });
        }
    };
    cx.simulate_mouse_down(at(row_center(0)), MouseButton::Left, Modifiers::default());
    settle(cx);
    cx.simulate_mouse_move(at(row_center(0) + 10.0), left, Modifiers::default());
    cx.simulate_mouse_move(at(row_center(2)), left, Modifiers::default());
    frames(cx, 5);
    assert_eq!(scroll.offset().y, px(0.0), "no edge is near");

    // The row's center stops at the edge, so its bottom is 18 past it: seven
    // pixels a tick.
    cx.simulate_mouse_move(at(400.0), left, Modifiers::default());
    frames(cx, 2);
    let before = scroll.offset().y;
    frames(cx, 10);
    assert_eq!(before - scroll.offset().y, px(70.0));

    // On to the end, where it stops and the row can land last.
    frames(cx, 100);
    assert_eq!(scroll.offset().y, -scroll.max_offset().y);
    cx.simulate_mouse_up(at(400.0), MouseButton::Left, Modifiers::default());
    settle(cx);
    assert_eq!(moves.borrow().as_slice(), [("key-0".into(), 19)]);

    // Up again from the last row, which now lies at the bottom.
    let row = f32::from(scroll.bounds().bottom()) - 18.0;
    cx.simulate_mouse_down(at(row), MouseButton::Left, Modifiers::default());
    settle(cx);
    cx.simulate_mouse_move(at(row - 10.0), left, Modifiers::default());
    cx.simulate_mouse_move(at(0.0), left, Modifiers::default());
    frames(cx, 120);
    assert_eq!(scroll.offset().y, px(0.0));
    cx.simulate_mouse_up(at(0.0), MouseButton::Left, Modifiers::default());
    settle(cx);
    assert_eq!(moves.borrow()[1..], [("key-19".into(), 0)]);
}

#[gpui::test]
fn theme_and_mode_switch_at_runtime(cx: &mut TestAppContext) {
    let cx = mount(cx, || Text::new("Hello").into_any_element());

    cx.update(|_, cx| {
        assert_eq!(cx.theme().astryx().name, "astryx");
        assert!(cx.theme().follows_system());

        Theme::set_theme(&themes::MATCHA, cx);
        Theme::set_mode(Mode::Dark, cx);
        assert_eq!(cx.theme().astryx().name, "matcha");
        assert_eq!(cx.theme().mode(), Mode::Dark);
        assert!(!cx.theme().follows_system());
        assert_eq!(*cx.tokens(), *themes::MATCHA.tokens(Mode::Dark));

        // GPUI Kit's base theme follows, so foundation pieces match.
        let accent = themes::MATCHA.dark.color.accent.hsla();
        assert_eq!(gpui::base::Theme::global(cx).tokens.colors.primary, accent);

        Theme::follow_system(cx);
        assert!(cx.theme().follows_system());
        assert_eq!(cx.theme().astryx().name, "matcha");
    });
}

fn many_components() -> AnyElement {
    div()
        .flex()
        .flex_col()
        .child(Heading::new(1, "Title"))
        .child(Text::new("Code").role(TextRole::Code))
        .child(
            Button::new("b", "Go")
                .variant(ButtonVariant::Primary)
                .elevation(Elevation::High),
        )
        .child(Button::new("busy", "Saving").loading(true).disabled(true))
        .child(IconButton::new("i", "Add", "+").tooltip("Add an item"))
        .child(Spinner::new("sp").size(SpinnerSize::Xl).label("Loading"))
        .child(Spinner::new("sq").shade(SpinnerShade::Inherit))
        .child(Badge::new("New").variant(BadgeVariant::Success))
        .child(
            Banner::new("n", BannerStatus::Warning, "Heads up")
                .description("Details below")
                .dismissable(true)
                .open(true)
                .elevation(Elevation::Low)
                .end_content(Button::new("e", "Act"))
                .child(Text::new("More")),
        )
        .child(Kbd::new("mod+shift+k"))
        .child(
            Card::new()
                .variant(CardVariant::Muted)
                .child(Divider::horizontal().label("or")),
        )
        .child(
            Card::new().child(
                Layout::new()
                    .header(
                        LayoutHeader::new()
                            .has_divider(true)
                            .child(Heading::new(4, "Files")),
                    )
                    .start(
                        LayoutPanel::new()
                            .width(px(80.0))
                            .has_divider(true)
                            .child("Nav"),
                    )
                    .content(LayoutContent::new().child("Body"))
                    .footer(LayoutFooter::new().has_divider(true).child("Done")),
            ),
        )
        .child(Divider::vertical().variant(DividerVariant::Strong))
        .child(Switch::new("s", "On").checked(true).size(ControlSize::Sm))
        .child(
            Slider::new("sl", "Volume")
                .value((25.0, 75.0))
                .value_display(SliderValueDisplay::Text)
                .marks([
                    SliderMark::new(0.0).label("0"),
                    SliderMark::new(100.0).label("100"),
                ])
                .width(px(200.0)),
        )
        .child(Checkbox::new("c", "On").checked(true))
        .child(Checkbox::new("m", "Some").indeterminate(true))
        .child(
            RadioList::new("r", "Pick")
                .value("a")
                .description("One of these")
                .item(RadioListItem::new("a", "A").description("First"))
                .item(RadioListItem::new("b", "B").disabled(true)),
        )
        .child(
            ProgressBar::new("p", "Upload")
                .value(40.0)
                .value_label(true)
                .variant(ProgressBarVariant::Warning),
        )
        .child(ProgressBar::new("q", "Canceled").value(30.0).disabled(true))
        .child(
            SegmentedControl::new("v", "View")
                .value("a")
                .item(SegmentedControlItem::new("a", "A"))
                .item(SegmentedControlItem::new("b", "B").disabled(true))
                .item(SegmentedControlItem::new("c", "C").label_hidden(true)),
        )
        .child(
            TabList::new("tabs")
                .value("a")
                .divider(true)
                .tab(Tab::new("a", "A").end_content(Badge::new("3")))
                .tab(Tab::new("b", "B").disabled(true))
                .tab(
                    Tab::new("c", "C")
                        .icon(div().size_full())
                        .label_hidden(true),
                ),
        )
        .child(
            TextInput::new("t", "Name")
                .value("Ada")
                .optional(true)
                .status(InputStatus::success("Looks good")),
        )
        .child(
            TextInput::new("u", "Email")
                .placeholder("you@example.com")
                .status(InputStatus::warning("Check this")),
        )
        .child(
            TextInput::new("v", "Code")
                .masked(true)
                .disabled(true)
                .status(InputStatus::error("Wrong")),
        )
        .child(
            NumberInput::new("n", "Seats")
                .value(4.0)
                .units("seats")
                .has_clear(true)
                .has_number_steppers(true)
                .status(InputStatus::error("Too many")),
        )
        .child(
            TextArea::new("w", "Bio")
                .value("Ada")
                .max_length(2)
                .status(InputStatus::warning("Too long")),
        )
        .child(TextArea::new("x", "Notes").disabled(true).rows(1))
        .child(
            SideNav::new("sn")
                .collapsible(true)
                .h(px(160.0))
                .header(SideNavHeading::new("sn-h", "App"))
                .child(
                    SideNavSection::new("Main")
                        .child(
                            SideNavItem::new("sn-1", "Home")
                                .icon_named("search")
                                .selected(true),
                        )
                        .child(SideNavItem::new("sn-2", "Disabled").disabled(true)),
                ),
        )
        .child(
            Popover::new("o", Button::new("o-trigger", "Open"))
                .open(true)
                .content(Text::new("Inside")),
        )
        .child(
            List::new("l")
                .dividers(true)
                .list_style(ListStyle::Decimal)
                .item(
                    ListItem::new("l-a", "A")
                        .description("First")
                        .align(ItemAlign::FirstLine)
                        .selected(true)
                        .on_click(|_, _, _| {}),
                )
                .item(
                    ListItem::new("l-b", "B")
                        .disabled(true)
                        .end_content(Badge::new("2")),
                ),
        )
        .child(
            Table::new("tbl")
                .striped(true)
                .hover(true)
                .selectable(true)
                .expandable(true)
                .columns([
                    TableColumn::new("name", "Name").sortable(true),
                    TableColumn::new("role", "Role").width(ColumnWidth::pixel(100.0)),
                ])
                .sort([TableSortEntry::ascending("name")])
                .rows([
                    TableRow::new("r1")
                        .selected(true)
                        .expanded(true)
                        .status(TableRowStatus::Success)
                        .detail(Text::new("Expanded detail"))
                        .cells([TableCell::text("Ada"), TableCell::text("Engineer")]),
                    TableRow::new("r2")
                        .cells([TableCell::text("Alan"), TableCell::text("Researcher")]),
                ]),
        )
        .into_any_element()
}

#[gpui::test]
fn every_component_renders_in_every_theme(cx: &mut TestAppContext) {
    let cx = mount(cx, many_components);

    for theme in themes::ALL {
        for mode in [Mode::Light, Mode::Dark] {
            cx.update(|window, cx| {
                Theme::set_theme(theme, cx);
                Theme::set_mode(mode, cx);
                window.draw(cx).clear(cx);
            });
        }
    }
}

#[gpui::test]
fn components_paint_a_theme_made_at_runtime(cx: &mut TestAppContext) {
    // Away from the corner, where the pointer rests and hovers it.
    let cx = mount(cx, || {
        div()
            .p(px(40.0))
            .child(Button::new("b", "Go").variant(ButtonVariant::Primary))
            .into_any_element()
    });
    let accents = [Color::rgba(0x0c8c_5aff), Color::rgba(0xbe3c_14ff)];
    for accent in accents {
        let theme = ThemeBuilder::new("brand", &themes::NEUTRAL)
            .set(tokens::Token::ColorAccent, TokenValue::Color(accent))
            .build();
        cx.update(|_, cx| Theme::set_theme(theme, cx));
        for candidate in accents {
            assert_eq!(paints(cx, candidate.hsla()), candidate == accent);
        }
        cx.update(|_, cx| assert_eq!(cx.theme().astryx().name, "brand"));
    }
}

#[gpui::test]
fn a_theme_file_is_followed_as_it_changes(cx: &mut TestAppContext) {
    let cx = mount(cx, || div().into_any_element());
    let path = std::env::temp_dir().join(format!("gpui-asterism-{}.json", std::process::id()));
    let write = |json: &str| std::fs::write(&path, json).unwrap();
    let loads = Rc::new(RefCell::new(Vec::new()));
    // What was reported since the last call, once the file is noticed.
    let settle = |cx: &mut VisualTestContext| {
        for _ in 0..3 {
            cx.executor().advance_clock(Duration::from_millis(200));
            cx.run_until_parked();
        }
        loads.borrow_mut().drain(..).collect::<Vec<String>>()
    };
    let radius = |cx: &mut VisualTestContext| cx.update(|_, cx| cx.tokens().radius.inner);
    let ok = vec!["loaded".to_owned()];

    write(r#"{"name": "a", "radius": {"base": 1, "multiplier": 1}}"#);
    let task = cx.update(|_, cx| {
        let loads = loads.clone();
        let task = Theme::watch_file(&path, cx, move |loaded, _| {
            loads
                .borrow_mut()
                .push(loaded.map_or_else(|error| error.to_string(), |()| "loaded".to_owned()));
        });
        assert_eq!(cx.tokens().radius.inner, 1.0, "the first frame has it");
        task
    });
    assert_eq!(settle(cx), ok, "and nothing is read again");

    write(r#"{"name": "ab", "radius": {"base": 22, "multiplier": 1}}"#);
    assert_eq!(settle(cx), ok);
    assert_eq!(radius(cx), 22.0);

    // A broken file is reported once, and leaves the theme.
    write(r#"{"name": "abc", "radius":"#);
    assert!(matches!(&settle(cx)[..], [error] if error.contains("line 1")));
    assert_eq!(radius(cx), 22.0);
    std::fs::remove_file(&path).unwrap();
    assert!(matches!(&settle(cx)[..], [error] if error.contains("cannot read")));
    assert_eq!(radius(cx), 22.0);

    // One caught half written is not reported at all.
    write(r#"{"name": "abcd", "#);
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
    write(r#"{"name": "abcd", "radius": {"base": 3, "multiplier": 1}}"#);
    assert_eq!(settle(cx), ok);
    assert_eq!(radius(cx), 3.0);

    drop(task);
    write(r#"{"name": "abcde", "radius": {"base": 44, "multiplier": 1}}"#);
    assert_eq!(settle(cx), Vec::<String>::new());
    assert_eq!(radius(cx), 3.0);
    std::fs::remove_file(&path).unwrap();
}

#[gpui::test]
fn a_replaced_theme_is_freed(cx: &mut TestAppContext) {
    let cx = mount(cx, many_components);
    let mut themes_made = Vec::new();
    let mut tokens_made = Vec::new();
    for (step, base) in (0..24).zip(themes::ALL.iter().cycle()) {
        let theme = Rc::new(
            ThemeBuilder::new("step", base)
                .accent(Color::rgba(0x0050_a0ff + ((step * 10) << 24)))
                .build(),
        );
        themes_made.push(Rc::downgrade(&theme));
        cx.update(|window, cx| {
            Theme::set_theme(theme, cx);
            for mode in [Mode::Light, Mode::Dark] {
                Theme::set_mode(mode, cx);
                window.draw(cx).clear(cx);
                tokens_made.push(Rc::downgrade(&cx.theme().tokens()));
                tokens_made.push(Rc::downgrade(&cx.theme().surface_tokens(mode)));
            }
        });
    }
    let alive = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
        });
        (
            themes_made.iter().filter(|t| t.strong_count() > 0).count(),
            tokens_made.iter().filter(|t| t.strong_count() > 0).count(),
        )
    };
    assert_eq!(alive(cx), (1, 4), "only the theme in use stays");
    cx.update(|_, cx| Theme::set_theme(&themes::DEFAULT, cx));
    assert_eq!(alive(cx), (0, 0));
}

/// Whether a quad painted exactly `color`.
fn paints(cx: &mut VisualTestContext, color: gpui_asterism::Hsla) -> bool {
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

#[gpui::test]
fn a_disabled_switch_paints_its_thumb_as_the_faded_group_shows(cx: &mut TestAppContext) {
    // Astryx fades the whole switch, so its thumb covers the track and
    // shows half-way to what lies behind the switch: the page, or the
    // background of the Card it is in.
    let cx = mount(cx, || {
        div()
            .flex()
            .child(Switch::new("page", "On the page").disabled(true))
            .child(
                Card::new()
                    .variant(CardVariant::Blue)
                    .child(Switch::new("card", "In a card").disabled(true)),
            )
            .into_any_element()
    });
    let (on_page, in_card, unfaded) = cx.update(|_, cx| {
        let c = &cx.tokens().color;
        let thumb = c.background_surface;
        let card = c.background_blue.over(c.background_body);
        (
            c.background_body.mix(thumb, 0.5).hsla(),
            card.mix(thumb, 0.5).hsla(),
            thumb.hsla(),
        )
    });
    assert!(paints(cx, on_page), "the thumb on the page");
    assert!(paints(cx, in_card), "the thumb in the card");
    assert!(!paints(cx, unfaded), "no thumb is left unfaded");
}

#[gpui::test]
fn a_disabled_switch_fades_into_the_background_an_app_paints(cx: &mut TestAppContext) {
    use gpui_asterism::{Section, on_background};

    const PANEL: Color = Color::rgba(0x204060FF);
    const TINT: Color = Color::rgba(0xFF000080);
    const CARD: Color = Color::rgba(0x106010FF);
    const SECTION: Color = Color::rgba(0x601060FF);
    let switch = |id: &'static str| Switch::new(id, id).disabled(true);
    let cx = mount(cx, move || {
        let tinted = on_background(TINT, div().bg(TINT.hsla()).child(switch("tint")));
        let panel = div().bg(PANEL.hsla()).child(switch("panel")).child(tinted);
        div()
            .child(on_background(PANEL, panel))
            .child(Card::new().bg(CARD.hsla()).child(switch("card")))
            .child(Section::new().bg(SECTION.hsla()).child(switch("section")))
            .into_any_element()
    });
    let thumb = cx.update(|_, cx| cx.tokens().color.background_surface);
    for (name, behind) in [
        ("an app's own element", PANEL),
        ("a tint over it", TINT.over(PANEL)),
        ("a card", CARD),
        ("a section", SECTION),
    ] {
        assert!(paints(cx, behind.mix(thumb, 0.5).hsla()), "{name}");
    }
}

#[gpui::test]
fn progress_bar_marks_read_on_what_they_sit_on_and_show_their_labels(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        ProgressBar::new("raise", "Fundraiser")
            .value(70.0)
            .mark(50.0, "Halfway")
            .mark(90.0, "Goal")
            .into_any_element()
    });
    // Each mark-sized quad's left edge and color.
    let marks = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            let c = &cx.tokens().color;
            let (on_fill, on_track) = (
                gpui::Background::from(c.on_accent.hsla()),
                gpui::Background::from(c.text_primary.hsla()),
            );
            window
                .rendered_scene()
                .quads
                .iter()
                .filter(|q| {
                    (q.bounds.size.width.0 / scale - 2.0).abs() < 0.01
                        && (q.bounds.size.height.0 / scale - 8.0).abs() < 0.01
                })
                .map(|q| {
                    let place = if q.background == on_fill {
                        "fill"
                    } else if q.background == on_track {
                        "track"
                    } else {
                        "other"
                    };
                    (q.bounds.origin.x.0 / scale, place)
                })
                .collect::<Vec<_>>()
        })
    };
    // The bar is 300px wide: marks center on 150 and 270.
    assert_eq!(marks(cx), [(149.0, "fill"), (269.0, "track")]);

    // The inverted surface, fading in or not, and bigger than a mark, which
    // may share its color.
    let label_shown = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let surface = cx.tokens().color.background_inverted.hsla();
            window.rendered_scene().quads.iter().any(|q| {
                q.background
                    .as_solid()
                    .is_some_and(|c| (c.h, c.s, c.l) == (surface.h, surface.s, surface.l))
                    && q.bounds.size.height.0 > 12.0 * window.scale_factor()
            })
        })
    };
    assert!(!label_shown(cx));
    let y = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let muted = gpui::Background::from(cx.tokens().color.background_muted.hsla());
        let track = window
            .rendered_scene()
            .quads
            .iter()
            .find(|q| q.background == muted)
            .map(|q| q.bounds)
            .expect("the track");
        (track.origin.y.0 + track.size.height.0 / 2.0) / scale
    });
    hover(cx, 270.0, y);
    wait(cx, 250);
    assert!(label_shown(cx), "the pointer rested on a mark");
    hover(cx, 20.0, 290.0);
    wait(cx, 150);
    assert!(!label_shown(cx), "the pointer left");

    activate(cx);
    press(cx, "tab");
    wait(cx, 50);
    assert!(label_shown(cx), "keyboard focus shows the label");
    // A square outline paints as plain strips of the ring's color, each the
    // ring's bounds clipped to its edge, taller than the track and its fill:
    // where they are centered.
    let ring = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            let color = gpui::Background::from(cx.tokens().focus.outline_color.hsla());
            let mut lefts: Vec<f32> = window
                .rendered_scene()
                .quads
                .iter()
                .filter(|q| q.background == color && q.bounds.size.height.0 / scale > 8.0)
                .map(|q| q.bounds.center().x.0 / scale)
                .collect();
            lefts.dedup();
            lefts
        })
    };
    assert_eq!(ring(cx), [150.0], "the focused mark shows its outline");
    press(cx, "tab");
    wait(cx, 50);
    assert_eq!(ring(cx), [270.0], "Tab moves on to the next mark");
}
#[gpui::test]
fn progress_bar_fill_eases_to_a_new_value(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(20.0));
    let cx = mount(cx, {
        let value = value.clone();
        move || {
            ProgressBar::new("upload", "Upload")
                .value(value.get())
                .into_any_element()
        }
    });
    // The fill's share of the track: the accent quad's width over the
    // track's.
    let share = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let c = &cx.tokens().color;
            let width = |color: gpui_asterism::Hsla| {
                let color = gpui::Background::from(color);
                window
                    .rendered_scene()
                    .quads
                    .iter()
                    .filter(|q| q.background == color)
                    .map(|q| q.bounds.size.width.0)
                    .fold(0.0_f32, f32::max)
            };
            width(c.accent.hsla()) / width(c.background_muted.hsla())
        })
    };
    assert!((share(cx) - 0.2).abs() < 0.01, "{}", share(cx));

    value.set(80.0);
    let start = share(cx);
    assert!(
        (start - 0.2).abs() < 0.01,
        "the fill starts where it was: {start}"
    );
    let medium = cx.update(|_, cx| cx.tokens().motion.duration.medium.as_millis() as u64);
    wait(cx, medium / 2);
    let midway = share(cx);
    assert!(
        midway > 0.25 && midway < 0.8,
        "the fill is on its way: {midway}"
    );
    wait(cx, medium);
    assert!((share(cx) - 0.8).abs() < 0.01, "{}", share(cx));

    // Under reduced motion a new value lands at once.
    cx.update(|_, cx| cx.set_reduce_motion(true));
    value.set(40.0);
    assert!((share(cx) - 0.4).abs() < 0.01, "{}", share(cx));
}

/// The opacity and top edge of the layer surface painted in `color`, at
/// whatever alpha. A layer shows from the frame after it opens, so this
/// draws twice.
fn layer_surface(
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
fn accessibility_tree(cx: &mut VisualTestContext) -> serde_json::Value {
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
fn accessibility_nodes(cx: &mut VisualTestContext) -> Vec<(String, Option<String>)> {
    let nodes = accessibility_tree(cx);
    let nodes = nodes.as_object().unwrap().values();
    let text = |node: &serde_json::Value, key: &str| node["aria"][key].as_str().map(str::to_owned);
    nodes
        .filter_map(|node| Some((text(node, "label")?, text(node, "description"))))
        .collect()
}

/// The nodes the next frame writes states on: whether a change is read out,
/// disabled, current, which GPUI's own dump leaves out.
fn written_nodes(cx: &mut VisualTestContext) -> Vec<gpui::accesskit::Node> {
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        window.refresh();
        gpui_asterism::aria::written(|| window.draw(cx).clear(cx))
    })
}

/// The names screen readers read out when they appear, and whether at once.
fn announced(cx: &mut VisualTestContext) -> Vec<(String, bool)> {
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
fn written_node(cx: &mut VisualTestContext, label: &str) -> gpui::accesskit::Node {
    let nodes = written_nodes(cx);
    let node = nodes.iter().find(|node| node.label() == Some(label));
    node.unwrap_or_else(|| panic!("no states on {label}: {nodes:?}"))
        .clone()
}

#[gpui::test]
fn status_messages_are_read_out_and_errors_at_once(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(TextInput::new("name", "Name").status(InputStatus::error("Name is taken")))
            .child(Switch::new("wifi", "Wi-Fi").status(InputStatus::warning("Weak signal")))
            .child(
                CheckboxList::new("days", "Days")
                    .item(CheckboxListItem::new("mon", "Monday"))
                    .status(InputStatus::error("Pick a day")),
            )
            .child(FieldStatus::new(InputStatusType::Success, "Saved").id("saved"))
            .child(FieldStatus::new(InputStatusType::Success, "Not told"))
            .child(
                Banner::new("quota", BannerStatus::Error, "Storage is full")
                    .description("Delete some files"),
            )
            .child(Spinner::new("working"))
            .into_any_element()
    });
    let mut said = announced(cx);
    said.sort();
    let expected = [
        ("Loading", false),
        ("Name is taken", true),
        ("Pick a day", true),
        ("Saved", false),
        ("Weak signal", false),
    ];
    assert_eq!(said, expected.map(|(text, now)| (text.to_owned(), now)));
}

#[gpui::test]
fn controls_say_that_they_are_disabled_required_or_wrong(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(ClickableCard::new("card", "Open card").disabled(true))
            .child(SelectableCard::new("plan", "Plan").disabled(true))
            .child(
                Slider::new("volume", "Volume")
                    .disabled(true)
                    .status(InputStatus::error("Too loud")),
            )
            .child(
                Token::new("tag", "Tag")
                    .disabled(true)
                    .on_click(|_, _, _| {}),
            )
            .child(
                RadioList::new("size", "Size")
                    .item(RadioListItem::new("s", "Small"))
                    .required(true)
                    .status(InputStatus::error("Pick a size")),
            )
            .into_any_element()
    });
    for name in ["Open card", "Plan", "Volume", "Tag"] {
        assert!(written_node(cx, name).is_disabled(), "{name}");
    }
    assert!(written_node(cx, "Volume").invalid().is_some());
    let sizes = written_node(cx, "Size");
    assert!(sizes.is_required() && sizes.invalid().is_some() && !sizes.is_disabled());
}

#[gpui::test]
fn the_current_page_is_marked_and_a_page_change_is_read_out(cx: &mut TestAppContext) {
    use gpui::accesskit::AriaCurrent;
    let page = Rc::new(Cell::new(2));
    let cx = mount(cx, {
        let page = page.clone();
        move || {
            let next = page.clone();
            div()
                .w(px(600.0))
                .child(
                    Breadcrumbs::new("trail")
                        .child(BreadcrumbItem::new("home", "Home").href("https://example.com"))
                        .child(BreadcrumbItem::new("team", "Team")),
                )
                .child(
                    Pagination::new("pages", page.get())
                        .total_pages(5)
                        .on_change(move |page, window, _| {
                            next.set(*page);
                            window.refresh();
                        }),
                )
                .into_any_element()
        }
    });
    activate(cx);
    let current = |cx: &mut VisualTestContext| -> Vec<String> {
        written_nodes(cx)
            .iter()
            .filter(|node| node.aria_current() == Some(AriaCurrent::Page))
            .filter_map(|node| node.label().map(str::to_owned))
            .collect()
    };
    assert_eq!(current(cx), ["Team", "Go to page 2"]);
    assert_eq!(announced(cx), [], "nothing changed yet");
    click_label(cx, "Go to page 4");
    assert_eq!(page.get(), 4);
    assert_eq!(current(cx), ["Team", "Go to page 4"]);
    assert_eq!(announced(cx), [("Page 4 of 5".to_owned(), false)]);
}

#[gpui::test]
fn a_conversation_reads_new_messages_and_waits_while_one_is_written(cx: &mut TestAppContext) {
    use gpui::accesskit::{Live, Role};
    let streaming = Rc::new(Cell::new(true));
    let cx = mount(cx, {
        let streaming = streaming.clone();
        move || {
            gpui_asterism::ChatMessageList::new("log")
                .streaming(streaming.get())
                .child("Hello")
                .into_any_element()
        }
    });
    let log = |cx: &mut VisualTestContext| {
        let nodes = written_nodes(cx);
        nodes
            .iter()
            .find(|node| node.role() == Role::Log)
            .map(|log| (log.live(), log.is_busy()))
    };
    assert_eq!(log(cx), Some((Some(Live::Polite), true)));
    streaming.set(false);
    assert_eq!(log(cx), Some((Some(Live::Polite), false)));
}

#[gpui::test]
fn texts_and_headings_are_read_once_each(cx: &mut TestAppContext) {
    let first = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let first = first.clone();
        move || {
            div()
                .when(first.get(), |this| this.child(Text::new("New")))
                .child(Heading::new(2, "Billing"))
                .child(Text::new("Paid monthly"))
                .child(Text::new("Same"))
                .child(Text::new("Same").selectable("same"))
                .child(Text::new(" "))
                .child(Link::new("terms", "Terms").href("https://example.com"))
                .child(
                    gpui_asterism::ChatMessage::new(
                        "hi",
                        gpui_asterism::ChatMessageSender::Assistant,
                    )
                    .child(gpui_asterism::ChatMessageBubble::new().child("Hello there")),
                )
                .into_any_element()
        }
    });
    let values = |cx: &mut VisualTestContext| {
        let texts = nodes_with_role(cx, "Label");
        let mut values: Vec<_> = texts
            .iter()
            .map(|text| text["value"].as_str().unwrap_or_default().to_owned())
            .collect();
        values.sort();
        values
    };
    let expected = ["Hello there", "Paid monthly", "Same", "Same"];
    assert_eq!(values(cx), expected);
    let headings = nodes_with_role(cx, "Heading");
    assert_eq!(headings.len(), 1);
    assert_eq!(headings[0]["label"], "Billing");

    // The others keep their nodes when a text comes before them.
    let ids = |cx: &mut VisualTestContext| -> BTreeSet<String> {
        let nodes = accessibility_tree(cx);
        nodes.as_object().unwrap().keys().cloned().collect()
    };
    let before = ids(cx);
    first.set(true);
    let after = ids(cx);
    assert!(before.is_subset(&after));
    assert_eq!(after.len(), before.len() + 1);
}

#[gpui::test]
fn moving_a_list_row_reads_its_place(cx: &mut TestAppContext) {
    let order = Rc::new(RefCell::new(vec!["milk", "eggs", "bread"]));
    let cx = mount_groceries(cx, &order);
    activate(cx);
    cx.update(|window, cx| window.focus_next(cx));
    press_settled(cx, "enter");
    assert_eq!(announced(cx), []);
    press_settled(cx, "down");
    let place = announced(cx);
    assert_eq!(place.len(), 1, "{place:?}");
    assert!(place[0].0.contains("milk") && place[0].0.contains('2'));
    press_settled(cx, "enter");
    let done = announced(cx);
    assert_eq!(done.len(), 1, "{done:?}");
    assert_ne!(done, place);
}

#[gpui::test]
fn a_typeahead_reads_its_results_and_the_highlighted_one(cx: &mut TestAppContext) {
    let log = TypeaheadLog::default();
    let cx = mount_typeahead(cx, &log, team(), |field| field);
    press_settled(cx, "tab");
    search_for(cx, "a");
    let results = announced(cx);
    assert!(
        results.iter().any(|(said, _)| said.contains('4')),
        "{results:?}"
    );
    press_settled(cx, "down");
    let option = announced(cx);
    assert!(
        option
            .iter()
            .any(|(said, _)| said == "Alan" || said == "Ada"),
        "{option:?}"
    );
}

#[gpui::test]
fn a_character_counter_speaks_near_its_limit_and_at_once_over_it(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new("abc"));
    let cx = mount(cx, {
        let value = value.clone();
        move || {
            TextArea::new("bio", "Bio")
                .value(*value.borrow())
                .max_length(10)
                .into_any_element()
        }
    });
    assert_eq!(announced(cx), []);
    *value.borrow_mut() = "abcdefghi";
    let near = announced(cx);
    assert!(near.len() == 1 && !near[0].1, "{near:?}");
    *value.borrow_mut() = "abcdefghijkl";
    let over = announced(cx);
    assert!(over.len() == 1 && over[0].1, "{over:?}");
}

#[gpui::test]
fn a_shown_toast_is_read_out(cx: &mut TestAppContext) {
    let cx = mount(cx, || div().child(ToastViewport::new()).into_any_element());
    activate(cx);
    cx.update(|_, cx| {
        show_toast(ToastOptions::new("Saved"), cx);
        show_toast(ToastOptions::new("Failed").kind(ToastType::Error), cx);
    });
    settle(cx);
    let mut said = announced(cx);
    said.sort();
    let expected = [("Failed".to_owned(), true), ("Saved".to_owned(), false)];
    assert_eq!(said, expected);
}

#[gpui::test]
fn controls_are_described_by_their_help_status_and_disabled_reason(cx: &mut TestAppContext) {
    let status = || InputStatus::error("Pick one");
    let cx = mount_in_root(cx, move || {
        div()
            .child(
                Switch::new("switch", "Wi-Fi")
                    .description("Nearby networks")
                    .status(status())
                    .disabled(true)
                    .disabled_message("Managed"),
            )
            .child(
                Checkbox::new("checkbox", "Terms")
                    .description("Read them")
                    // Shown, and said, only while disabled.
                    .disabled_message("Managed"),
            )
            .child(
                RadioList::new("radios", "Contact")
                    .description("How we reach you")
                    .item(RadioListItem::new("email", "Email").description("Daily"))
                    .item(RadioListItem::new("sms", "SMS"))
                    .disabled(true)
                    .disabled_message("Managed"),
            )
            .child(
                CheckboxList::new("checks", "Alerts")
                    .status(status())
                    .item(CheckboxListItem::new("push", "Push").description("At once")),
            )
            .child(
                Selector::new("selector", "Fruit")
                    .description("Your favorite")
                    .status(status()),
            )
            .child(
                Slider::new("slider", "Volume")
                    .description("Output level")
                    .required(true),
            )
            .child(Button::new("save", "Save").tooltip("Saves the draft"))
            .child(Button::new("copy", "Copy").tooltip("Copy"))
            .child(Avatar::new("jane").name("Jane").tooltip("Engineer"))
            .child(
                Avatar::new("ada")
                    .name("Ada")
                    .tooltip("Designer")
                    .href("https://example.com"),
            )
            .child(Avatar::new("tom").name("Tom"))
            .into_any_element()
    });
    let nodes = accessibility_nodes(cx);
    for (label, expected) in [
        ("Wi-Fi", Some("Nearby networks Pick one Managed")),
        ("Terms", Some("Read them")),
        ("Contact", Some("How we reach you Managed")),
        ("Email", Some("Daily Managed")),
        ("SMS", Some("Managed")),
        ("Alerts", Some("Pick one")),
        ("Push", Some("At once")),
        ("Fruit", Some("Your favorite Pick one")),
        ("Volume", Some("Output level Required")),
        ("Save", Some("Saves the draft")),
        ("Copy", None),
        ("Jane", Some("Engineer")),
        ("Ada", Some("Designer")),
        ("Tom", None),
    ] {
        let said: Vec<_> = nodes.iter().filter(|(name, _)| name == label).collect();
        assert!(!said.is_empty(), "{label} is missing");
        assert!(
            said.iter().any(|(_, said)| said.as_deref() == expected),
            "{label}: {said:?}"
        );
    }
}

/// Whether `inner` is somewhere under `outer`, both by name.
fn is_within(tree: &serde_json::Value, outer: &str, inner: &str) -> bool {
    let named = |name: &str| {
        let nodes = tree.as_object().unwrap().iter();
        let mut ids = nodes.filter(|(_, node)| node["aria"]["label"] == name);
        ids.next().unwrap_or_else(|| panic!("no {name}")).0.clone()
    };
    let (outer, mut at) = (named(outer), named(inner));
    while at != outer {
        let nodes = tree.as_object().unwrap().iter();
        let holds = |node: &serde_json::Value| {
            let children = node["children"].as_array();
            children.is_some_and(|ids| {
                ids.iter()
                    .any(|id| id.as_str().map_or(id.to_string(), str::to_owned) == at)
            })
        };
        match nodes.into_iter().find(|(_, node)| holds(node)) {
            Some((parent, _)) => at.clone_from(parent),
            None => return false,
        }
    }
    true
}

#[gpui::test]
fn text_fields_sit_in_a_group_that_says_their_help_and_states(cx: &mut TestAppContext) {
    let error = || InputStatus::error("Fix it");
    let cx = mount_in_root(cx, move || {
        div()
            .child(
                TextInput::new("name", "Name")
                    .description("As on your card")
                    .required(true)
                    .status(error())
                    .loading(true),
            )
            .child(TextArea::new("bio", "Bio").description("A few words"))
            .child(
                NumberInput::new("age", "Age")
                    .disabled(true)
                    .disabled_message("Managed"),
            )
            .child(DateInput::new("day", "Day").description("Any weekday"))
            .child(TimeInput::new("time", "Time").description("Local time"))
            .child(DateTimeInput::new("start", "Start").description("When it opens"))
            .child(TextInput::new("plain", "Plain"))
            .child(TextInput::new("off", "Off").disabled(true))
            .into_any_element()
    });
    let tree = accessibility_tree(cx);
    for (group, field) in [
        ("Required As on your card Fix it", "Name"),
        ("A few words", "Bio"),
        ("Managed", "Age"),
        ("Any weekday", "Day"),
        ("Local time", "Time"),
    ] {
        assert!(is_within(&tree, group, field), "{field} is not in {group}");
    }
    let groups: Vec<_> = nodes_with_role(cx, "Group")
        .iter()
        .map(|node| node["label"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert!(groups.iter().any(|name| name == "When it opens"));
    assert!(groups.iter().all(|name| name != "Plain"), "{groups:?}");

    let name = written_node(cx, "Required As on your card Fix it");
    assert!(name.is_required() && name.is_busy() && !name.is_disabled());
    assert!(name.invalid().is_some());
    assert!(written_node(cx, "Managed").is_disabled());
    // With nothing to say but its state, the group takes the field's name.
    assert!(written_node(cx, "Off").is_disabled());
}

#[gpui::test]
fn a_text_field_keeps_its_text_and_focus_as_its_group_gets_something_to_say(
    cx: &mut TestAppContext,
) {
    let wrong = Rc::new(Cell::new(false));
    let shown = wrong.clone();
    let cx = mount_in_root(cx, move || {
        TextInput::new("name", "Name")
            .value("Ada")
            .when(shown.get(), |this| this.status(InputStatus::error("Taken")))
            .into_any_element()
    });
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "tab");
    let editor = |cx: &mut VisualTestContext| {
        let tree = accessibility_tree(cx);
        let nodes = tree.as_object().unwrap().iter();
        let mut fields = nodes.filter(|(_, node)| node["aria"]["role"] == "TextInput");
        fields.next().expect("a field").0.clone()
    };
    let before = editor(cx);
    let focus = cx.update(|window, cx| window.focused(cx));
    assert!(focus.is_some());
    wrong.set(true);
    assert_eq!(editor(cx), before);
    assert_eq!(cx.update(|window, cx| window.focused(cx)), focus);
    assert!(is_within(&accessibility_tree(cx), "Taken", "Name"));
}

/// The names of the buttons drawn, in their order on screen.
fn shown_buttons(cx: &mut VisualTestContext) -> Vec<String> {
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

#[gpui::test]
fn an_overflow_list_folds_and_unfolds_with_its_width(cx: &mut TestAppContext) {
    let width = Rc::new(Cell::new(300.0));
    let told = Rc::new(RefCell::new(Vec::new()));
    let (shown, heard) = (width.clone(), told.clone());
    let cx = mount_in_root(cx, move || {
        let heard = heard.clone();
        let list = OverflowList::new("actions")
            .children(["Save", "Share", "Export"].map(|name| Button::new(name, name)))
            .overflow_renderer(|folded, _, _| Button::new("more", format!("{folded:?}")))
            .on_overflow_change(move |folded, _, _| heard.borrow_mut().push(folded.to_vec()));
        div()
            .w(px(shown.get()))
            .child(list.into_any_element())
            .into_any_element()
    });
    assert_eq!(shown_buttons(cx), ["Save", "Share", "Export"]);
    settle(cx);
    assert!(told.borrow().is_empty(), "nothing folded yet");

    width.set(200.0);
    assert_eq!(shown_buttons(cx), ["Save", "[1, 2]"]);
    settle(cx);
    assert_eq!(*told.borrow(), [vec![1, 2]]);

    // Tab goes over what is shown only.
    press(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("Save"));
    press(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("[1, 2]"));

    width.set(300.0);
    assert_eq!(shown_buttons(cx), ["Save", "Share", "Export"]);
    settle(cx);
    assert_eq!(*told.borrow(), [vec![1, 2], vec![]]);
}

#[gpui::test]
fn an_overflow_list_gives_way_before_its_siblings(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .flex()
            .w(px(280.0))
            .child(
                OverflowList::new("actions")
                    .children(["Save", "Share", "Export"].map(|name| Button::new(name, name)))
                    .overflow_renderer(|folded, _, _| {
                        Button::new("more", format!("+{}", folded.len()))
                    }),
            )
            .child(Button::new("last", "Settings"))
            .into_any_element()
    });
    let buttons = shown_buttons(cx);
    assert_eq!(buttons.first().map(String::as_str), Some("Save"));
    assert_eq!(buttons.last().map(String::as_str), Some("Settings"));
    assert!(buttons.iter().any(|name| name.starts_with('+')));
    let right = cx.update(|window, _| {
        let last = window.find_all_by_role(Role::Button);
        let last = last.iter().map(|button| button.bounds().right());
        last.fold(px(0.0), gpui::Pixels::max)
    });
    assert!(right <= px(280.5), "{right:?}");
}

#[gpui::test]
fn folded_items_go_in_a_menu(cx: &mut TestAppContext) {
    let picked = Rc::new(RefCell::new(Vec::new()));
    let log = picked.clone();
    let cx = mount_in_root(cx, move || {
        const NAMES: [&str; 4] = ["Save", "Share", "Export", "Archive"];
        let log = log.clone();
        div()
            .w(px(180.0))
            .child(
                OverflowList::new("actions")
                    .children(NAMES.map(|name| Button::new(name, name)))
                    .overflow_renderer(move |folded, _, _| {
                        let items = folded.iter().map(|&place| {
                            let log = log.clone();
                            DropdownMenuItem::new(NAMES[place])
                                .on_click(move |_, _, _| log.borrow_mut().push(NAMES[place]))
                        });
                        DropdownMenu::new("more")
                            .button(Button::new("more-button", "More"))
                            .children(items)
                    }),
            )
            .into_any_element()
    });
    assert_eq!(shown_buttons(cx), ["Save", "More"]);
    click_label(cx, "More");
    click_label(cx, "Export");
    assert_eq!(*picked.borrow(), ["Export"]);
}

/// The names of [`logged`] blocks in the order they paint.
type PaintLog = Rc<RefCell<Vec<&'static str>>>;

/// A block that writes `name` to `log` when it paints.
fn logged(log: &PaintLog, name: &'static str) -> gpui_asterism::Div {
    let log = log.clone();
    div().size(px(20.0)).child(
        gpui_asterism::canvas(|_, _, _| {}, move |_, (), _, _| log.borrow_mut().push(name))
            .size_full(),
    )
}

/// The order the blocks paint in, once every layer has opened.
fn painted_order(cx: &mut VisualTestContext, log: &PaintLog) -> Vec<&'static str> {
    for _ in 0..3 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        wait(cx, 1_000);
    }
    log.borrow_mut().clear();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    log.borrow().clone()
}

#[gpui::test]
fn layers_opened_in_a_dialog_paint_over_it(cx: &mut TestAppContext) {
    fn popover(content: impl IntoElement) -> AnyElement {
        Popover::new("popover", Button::new("go", "Go"))
            .content(content)
            .open(true)
            .into_any_element()
    }
    type Layer = fn(&PaintLog) -> AnyElement;
    let layers: [(&[&str], Layer); 5] = [
        (&["dialog", "tooltip"], |log| {
            Tooltip::new("tip", Button::new("go", "Go"))
                .content(logged(log, "tooltip"))
                .open(true)
                .into_any_element()
        }),
        (&["dialog", "hover card"], |log| {
            HoverCard::new("card", Button::new("go", "Go"))
                .content(logged(log, "hover card"))
                .open(true)
                .into_any_element()
        }),
        (&["dialog", "popover"], |log| {
            popover(logged(log, "popover"))
        }),
        (&["dialog", "popover", "tooltip"], |log| {
            popover(
                Tooltip::new("tip", logged(log, "popover"))
                    .content(logged(log, "tooltip"))
                    .open(true),
            )
        }),
        (&["dialog", "popover", "inner dialog"], |log| {
            let inner = Dialog::new("inner").open(true);
            popover(
                div()
                    .child(logged(log, "popover"))
                    .child(inner.child(logged(log, "inner dialog"))),
            )
        }),
    ];
    for (expected, layer) in layers {
        let log = PaintLog::default();
        let cx = mount_in_root(cx, {
            let log = log.clone();
            move || {
                Dialog::new("dialog")
                    .open(true)
                    .child(logged(&log, "dialog"))
                    .child(layer(&log))
                    .into_any_element()
            }
        });
        assert_eq!(painted_order(cx, &log), expected);
    }
}

/// A card whose button has focus stays while keys are pressed, and gives
/// focus to its trigger as it closes.
#[gpui::test]
fn a_hover_card_keeps_focus_through_keys_and_gives_it_back(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        // The trigger is at the window's corner, where a frame drawn between
        // two moves puts a test's pointer.
        div()
            .child(
                HoverCard::new("card", Button::new("trigger", "Profile"))
                    .placement(gpui_asterism::PopoverPlacement::Below)
                    .content(Button::new("follow", "Follow")),
            )
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    let rest = |cx: &mut VisualTestContext| {
        for _ in 0..3 {
            wait(cx, 500);
            settle(cx);
        }
    };
    let click_follow = |cx: &mut VisualTestContext| {
        let (x, y) = center_of_label(cx, "Profile");
        hover(cx, x, y);
        rest(cx);
        let (x, y) = center_of_label(cx, "Follow");
        hover(cx, x, y);
        click(cx, x, y);
        assert_eq!(focused_label(cx).as_deref(), Some("Follow"));
    };
    click_follow(cx);
    press_settled(cx, "left");
    rest(cx);
    assert_eq!(focused_label(cx).as_deref(), Some("Follow"));
    press_settled(cx, "escape");
    rest(cx);
    assert_eq!(nodes_with_role(cx, "Button").len(), 2, "it is closed");
    assert_eq!(focused_label(cx).as_deref(), Some("Profile"));

    cx.simulate_mouse_move(point(px(290.0), px(290.0)), None, Modifiers::default());
    click_follow(cx);
    // No frame is drawn before the card has gone.
    cx.simulate_mouse_move(point(px(290.0), px(290.0)), None, Modifiers::default());
    wait(cx, 100);
    wait(cx, 200);
    assert_eq!(nodes_with_role(cx, "Button").len(), 2, "the pointer left");
    assert_eq!(focused_label(cx).as_deref(), Some("Profile"));
}

/// A hover card its owner closes, by a button of its own or by turning it
/// off, gives focus back to its trigger too, and leaves it elsewhere.
#[gpui::test]
fn a_hover_card_closed_by_its_owner_gives_focus_back(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let enabled = Rc::new(Cell::new(true));
    let cx = mount_in_root(cx, {
        let open = open.clone();
        move || {
            let close = open.clone();
            let disable = enabled.clone();
            div()
                .child(
                    HoverCard::new("card", Button::new("trigger", "Profile"))
                        .placement(gpui_asterism::PopoverPlacement::Below)
                        .open(open.get())
                        .content(Button::new("done", "Done").on_click(move |_, window, _| {
                            close.set(false);
                            window.refresh();
                        })),
                )
                .child(div().h(px(80.0)))
                .child(
                    HoverCard::new("other", Button::new("team", "Team"))
                        .placement(gpui_asterism::PopoverPlacement::Below)
                        .default_open(true)
                        .enabled(enabled.get())
                        .content(Button::new("off", "Off").on_click(move |_, window, _| {
                            disable.set(false);
                            window.refresh();
                        })),
                )
                .into_any_element()
        }
    });
    activate(cx);
    settle(cx);
    wait(cx, 500);
    settle(cx);
    for (button, trigger) in [("Done", "Profile"), ("Off", "Team")] {
        let (x, y) = center_of_label(cx, button);
        click(cx, x, y);
        settle(cx);
        assert_eq!(focused_label(cx).as_deref(), Some(trigger));
    }
    assert_eq!(nodes_with_role(cx, "Button").len(), 2, "both are closed");

    open.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    open.set(false);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(
        focused_label(cx).as_deref(),
        Some("Team"),
        "focus was not in it"
    );
}

#[gpui::test]
fn a_dialog_paints_over_the_page_layers_but_under_toasts(cx: &mut TestAppContext) {
    let log = PaintLog::default();
    let cx = mount_in_root(cx, {
        let log = log.clone();
        move || {
            div()
                .child(ToastViewport::new())
                .child(
                    Dialog::new("dialog")
                        .open(true)
                        .child(logged(&log, "dialog")),
                )
                .child(
                    HoverCard::new("card", Button::new("go", "Go"))
                        .content(logged(&log, "page card"))
                        .open(true),
                )
                .into_any_element()
        }
    });
    let toast = ToastOptions::new("Saved").end_content({
        let log = log.clone();
        move |_, _| {
            Tooltip::new("toast-tip", logged(&log, "toast"))
                .content(logged(&log, "toast tooltip"))
                .open(true)
                .into_any_element()
        }
    });
    cx.update(|_, cx| show_toast(toast, cx));
    assert_eq!(
        painted_order(cx, &log),
        ["page card", "dialog", "toast", "toast tooltip"]
    );
}

fn tooltip_surface(cx: &mut VisualTestContext) -> Option<(f32, f32)> {
    layer_surface(cx, |t| t.color.background_inverted)
}

/// The keyboard hint's surface below a control at the window's top: its
/// opacity and its top, once it shows. The page and a selected segment
/// share the popover's color, so only a quad below the control counts.
fn keyboard_hint(cx: &mut VisualTestContext) -> Option<(f32, f32)> {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let surface = cx.tokens().color.background_popover.hsla();
        let scale = window.scale_factor();
        // The scene may split a rounded quad into tiles; the topmost is the
        // surface's edge.
        window
            .rendered_scene()
            .quads
            .iter()
            .filter_map(|q| {
                let color = q.background.as_solid()?;
                let top = q.bounds.origin.y.0 / scale;
                let same = (color.h - surface.h).abs() < 1e-4
                    && (color.s - surface.s).abs() < 1e-4
                    && (color.l - surface.l).abs() < 1e-4;
                (same && top > 34.0 && q.bounds.size.height.0 / scale < 60.0)
                    .then(|| (color.a / surface.a, top))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    })
}

#[gpui::test]
fn a_segmented_control_shows_its_keyboard_hint_once(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, segmented(&value, &changes, false));
    activate(cx);
    assert!(keyboard_hint(cx).is_none());

    // Tab into the group: the hint fades in below the focused segment.
    press(cx, "tab");
    wait(cx, 200);
    let (opacity, top) = keyboard_hint(cx).expect("the hint shows on keyboard entry");
    // The segment is the control's height less the track's 2px padding.
    let below = cx.update(|_, cx| cx.tokens().size.element_md - 2.0 + cx.tokens().space.s2);
    assert_eq!(opacity, 1.0);
    assert!((top - below).abs() < 0.01, "below the segment: {top}");

    // The first arrow key moves on as ever and dismisses the hint.
    press(cx, "left");
    assert_eq!(&*value.borrow(), "day");
    wait(cx, 200);
    assert!(keyboard_hint(cx).is_none(), "an arrow key dismisses it");

    // Once dismissed, it does not come back for this control.
    cx.update(|window, cx| window.blur(cx));
    press(cx, "tab");
    wait(cx, 200);
    assert!(keyboard_hint(cx).is_none());
}

#[gpui::test]
fn a_toolbar_shows_its_keyboard_hint_once(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .child(
                Toolbar::new("tools", "Tools")
                    .start(Button::new("cut", "Cut"))
                    .start(Button::new("copy", "Copy")),
            )
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    press(cx, "tab");
    settle(cx);
    wait(cx, 200);
    let (opacity, top) = keyboard_hint(cx).expect("the hint shows on keyboard entry");
    let (_, center) = center_of(cx, "Cut");
    let below = cx.update(|_, cx| cx.tokens().size.element_md / 2.0 + cx.tokens().space.s2);
    assert_eq!(opacity, 1.0);
    assert!((top - center - below).abs() < 0.01, "below Cut: {top}");

    press(cx, "right");
    settle(cx);
    wait(cx, 200);
    assert_eq!(focused_label(cx).as_deref(), Some("Copy"));
    assert!(keyboard_hint(cx).is_none(), "an arrow key dismisses it");
    for key in ["tab", "shift-tab"] {
        press_settled(cx, key);
    }
    wait(cx, 200);
    assert_eq!(focused_label(cx).as_deref(), Some("Copy"));
    assert!(keyboard_hint(cx).is_none(), "it does not come back");
}

#[gpui::test]
fn escape_dismisses_the_keyboard_hint_and_leaves_focus(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, segmented(&value, &changes, false));
    activate(cx);
    press(cx, "tab");
    wait(cx, 200);
    assert!(keyboard_hint(cx).is_some());
    press(cx, "escape");
    wait(cx, 200);
    assert!(keyboard_hint(cx).is_none());
    press(cx, "right");
    assert_eq!(&*value.borrow(), "day", "focus stayed in the group");
}

#[gpui::test]
fn a_disabled_segmented_control_shows_its_message_on_hover(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        SegmentedControl::new("view", "View")
            .value("day")
            .disabled(true)
            .disabled_message("Views load after sign-in")
            .item(SegmentedControlItem::new("day", "Day"))
            .item(SegmentedControlItem::new("week", "Week"))
            .into_any_element()
    });
    hover(cx, 20.0, 16.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the message shows on hover");
}

#[gpui::test]
fn an_enabled_segmented_control_shows_no_disabled_message(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        SegmentedControl::new("view", "View")
            .value("day")
            .disabled_message("Views load after sign-in")
            .item(SegmentedControlItem::new("day", "Day"))
            .item(SegmentedControlItem::new("week", "Week"))
            .into_any_element()
    });
    hover(cx, 20.0, 16.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_none());
}
#[gpui::test]
fn a_pointer_focus_shows_no_keyboard_hint(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, segmented(&value, &changes, false));
    activate(cx);
    click(cx, 50.0, 16.0);
    wait(cx, 200);
    assert!(keyboard_hint(cx).is_none());
}

#[gpui::test]
fn a_tab_list_shows_its_keyboard_hint_on_keyboard_entry(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("activity")));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, tab_list(&value, &picks));
    activate(cx);
    press(cx, "tab");
    wait(cx, 200);
    assert!(
        keyboard_hint(cx).is_some(),
        "the hint shows on keyboard entry"
    );
    // Leaving the list dismisses it.
    cx.update(|window, cx| window.blur(cx));
    wait(cx, 200);
    assert!(keyboard_hint(cx).is_none());
}

#[gpui::test]
fn popover_fades_and_slides_in_each_time_it_opens(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let cx = mount(cx, popover(&painted, |popover| popover));
    let fast_max = cx.update(|_, cx| cx.tokens().motion.duration.fast_max.as_millis() as u64);
    let step = cx.update(|_, cx| cx.tokens().space.s1);
    let surface = |cx: &mut VisualTestContext| layer_surface(cx, |t| t.color.background_popover);
    for _ in 0..2 {
        click(cx, 10.0, 10.0);
        wait(cx, 10);
        let (opacity, start) = surface(cx).expect("open");
        assert!(opacity > 0.0 && opacity < 0.5, "it starts faded: {opacity}");
        wait(cx, fast_max);
        let (opacity, end) = surface(cx).expect("open");
        assert_eq!(opacity, 1.0);
        assert!(
            end > start && end - start <= step + 0.01,
            "below its trigger, it slides down: {start} to {end}"
        );
        press(cx, "escape");
        assert!(surface(cx).is_none());
    }
}

#[gpui::test]
fn a_popover_flips_above_a_trigger_near_the_window_bottom(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let build = popover(&painted, |popover| popover);
    let cx = mount(cx, move || {
        div().pt(px(250.0)).child(build()).into_any_element()
    });
    cx.simulate_resize(gpui_asterism::size(px(300.0), px(300.0)));
    click(cx, 10.0, 260.0);
    let fast_max = cx.update(|_, cx| cx.tokens().motion.duration.fast_max.as_millis() as u64);
    wait(cx, fast_max);
    let (_, top) = layer_surface(cx, |t| t.color.background_popover).expect("open");
    // Its 40px content and padding fit above the trigger, not below it.
    assert!(top + 40.0 < 250.0, "it opens above its trigger: {top}");
}

#[gpui::test]
fn tooltip_fades_and_slides_in_unless_motion_is_reduced(cx: &mut TestAppContext) {
    let shown = Shown::default();
    let cx = mount(cx, tooltip(&shown, button_tooltip, |tooltip| tooltip));
    let fast_max = cx.update(|_, cx| cx.tokens().motion.duration.fast_max.as_millis() as u64);
    hover(cx, 10.0, 10.0);
    wait(cx, 200);
    // It shows fully transparent, which paints nothing, so look a moment on.
    assert!(tooltip_surface(cx).is_none());
    wait(cx, 10);
    let (opacity, start) = tooltip_surface(cx).expect("shown");
    assert!(opacity > 0.0 && opacity < 0.5, "it starts faded: {opacity}");
    wait(cx, fast_max);
    let (opacity, end) = tooltip_surface(cx).expect("shown");
    assert_eq!(opacity, 1.0);
    // The button sits at the window's top, so the tooltip flips below it
    // and slides down, away from it, by the room to the trigger
    // (`--spacing-1`, less than a `--spacing-2` step).
    let step = cx.update(|_, cx| cx.tokens().space.s1);
    assert!(
        end > start && end - start <= step + 0.01,
        "it slides away from the trigger: {start} to {end}"
    );

    hover(cx, 290.0, 290.0);
    wait(cx, 500);
    assert!(tooltip_surface(cx).is_none());
    cx.update(|_, cx| cx.set_reduce_motion(true));
    hover(cx, 10.0, 10.0);
    wait(cx, 200);
    assert_eq!(
        tooltip_surface(cx),
        Some((1.0, end)),
        "under reduced motion it appears in place at once"
    );
}
#[gpui::test]
fn slider_steps_with_keyboard_and_reports_change_and_end(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(50.0_f32));
    let changes = Rc::new(RefCell::new(Vec::<SliderValue>::new()));
    let ends = Rc::new(RefCell::new(Vec::<SliderValue>::new()));
    let cx = mount_in_root(cx, {
        let value = value.clone();
        let changes = changes.clone();
        let ends = ends.clone();
        move || {
            let v = value.clone();
            let c = changes.clone();
            let e = ends.clone();
            Slider::new("vol", "Volume")
                .value(value.get())
                .min(0.0)
                .max(100.0)
                .step(5.0)
                .width(px(200.0))
                .on_change(move |next, _, _| {
                    v.set(next.end());
                    c.borrow_mut().push(*next);
                })
                .on_change_end(move |next, _, _| {
                    e.borrow_mut().push(*next);
                })
                .into_any_element()
        }
    });

    press(cx, "tab");
    press(cx, "right");
    assert_eq!(value.get(), 55.0);
    press(cx, "left");
    assert_eq!(value.get(), 50.0);
    press(cx, "pageup");
    assert_eq!(value.get(), 100.0);
    press(cx, "home");
    assert_eq!(value.get(), 0.0);
    press(cx, "end");
    assert_eq!(value.get(), 100.0);

    assert_eq!(
        *changes.borrow(),
        vec![
            SliderValue::Single(55.0),
            SliderValue::Single(50.0),
            SliderValue::Single(100.0),
            SliderValue::Single(0.0),
            SliderValue::Single(100.0),
        ]
    );
    assert_eq!(*ends.borrow(), *changes.borrow());
}

#[gpui::test]
fn range_slider_steps_each_thumb_and_enforces_min_steps_between_thumbs(cx: &mut TestAppContext) {
    let range = Rc::new(Cell::new((30.0_f32, 50.0_f32)));
    let cx = mount_in_root(cx, {
        let range = range.clone();
        move || {
            let r = range.clone();
            Slider::new("price", "Price")
                .value(range.get())
                .min(0.0)
                .max(100.0)
                .step(5.0)
                .min_steps_between_thumbs(2)
                .width(px(200.0))
                .on_change(move |next, _, _| {
                    r.set((next.start(), next.end()));
                })
                .into_any_element()
        }
    });

    // First Tab lands on the minimum (start) thumb.
    press(cx, "tab");
    press(cx, "right");
    assert_eq!(range.get(), (35.0, 50.0));
    press(cx, "right");
    assert_eq!(range.get(), (40.0, 50.0));
    // Further right is blocked by min_steps_between_thumbs = 2 (gap = 10).
    press(cx, "right");
    assert_eq!(range.get(), (40.0, 50.0));

    // Second Tab moves to the maximum (end) thumb.
    press(cx, "tab");
    press(cx, "left");
    assert_eq!(range.get(), (40.0, 50.0), "end thumb stops at min gap");
    press(cx, "right");
    assert_eq!(range.get(), (40.0, 55.0));
}

/// What a slider reported.
#[derive(Clone, Default)]
struct Slid {
    changes: Rc<RefCell<Vec<SliderValue>>>,
    ends: Rc<RefCell<Vec<SliderValue>>>,
}

impl Slid {
    fn changes(&self) -> Vec<SliderValue> {
        std::mem::take(&mut self.changes.borrow_mut())
    }

    fn ends(&self) -> Vec<SliderValue> {
        std::mem::take(&mut self.ends.borrow_mut())
    }
}

/// A slider from 0 to 100 whose thumb travels two pixels for each, from
/// x = 10, with its middle at y = 10.
fn mount_slider<'a>(
    cx: &'a mut TestAppContext,
    value: SliderValue,
    slid: &Slid,
    with: impl Fn(Slider) -> Slider + 'static,
) -> &'a mut VisualTestContext {
    let value = Rc::new(Cell::new(value));
    let slid = slid.clone();
    let cx = mount_in_root(cx, move || {
        let (value, changes, ends) = (value.clone(), slid.changes.clone(), slid.ends.clone());
        let slider = Slider::new("slider", "Price")
            .label_hidden(true)
            .value(value.get())
            .width(px(220.0))
            .on_change(move |next, _, _| {
                value.set(*next);
                changes.borrow_mut().push(*next);
            })
            .on_change_end(move |next, _, _| ends.borrow_mut().push(*next));
        with(slider).into_any_element()
    });
    activate(cx);
    settle(cx);
    cx
}

/// The point of a [`mount_slider`] at `value`.
fn on_track(value: f32) -> At {
    point(px(10.0 + value * 2.0), px(10.0))
}

fn drag_to(cx: &mut VisualTestContext, at: At) {
    cx.simulate_mouse_move(at, Some(MouseButton::Left), Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn press_at(cx: &mut VisualTestContext, at: At) {
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn a_press_on_a_range_track_moves_the_nearest_thumb_and_drags_it(cx: &mut TestAppContext) {
    let slid = Slid::default();
    let range = SliderValue::Range;
    let cx = mount_slider(cx, range(20.0, 80.0), &slid, |slider| slider);
    press_at(cx, on_track(60.0));
    assert_eq!(slid.changes(), [range(20.0, 60.0)]);
    assert_eq!(focused_node(cx).as_deref(), Some("Maximum value"));
    drag_to(cx, on_track(70.0));
    // Far off the track, twice at one value.
    drag_to(cx, on_track(40.0) + point(px(0.0), px(200.0)));
    drag_to(cx, on_track(40.0));
    assert_eq!(slid.changes(), [range(20.0, 70.0), range(20.0, 40.0)]);
    drag_to(cx, on_track(5.0));
    assert_eq!(
        slid.changes(),
        [range(20.0, 20.0)],
        "the thumbs do not pass"
    );
    assert_eq!(slid.ends(), []);
    let_go(cx, on_track(5.0), MouseButton::Left);
    assert_eq!(slid.ends(), [range(20.0, 20.0)]);
    drag_to(cx, on_track(50.0));
    assert_eq!(slid.changes(), [], "let go");
}

#[gpui::test]
fn a_thumb_moves_by_as_much_as_the_pointer_that_holds_it(cx: &mut TestAppContext) {
    let slid = Slid::default();
    let single = SliderValue::Single;
    let cx = mount_slider(cx, single(50.0), &slid, |slider| slider);
    let held = on_track(50.0) + point(px(8.0), px(0.0));
    press_at(cx, held);
    drag_to(cx, held + point(px(0.0), px(3.0)));
    assert_eq!(slid.changes(), [], "it stays under an off-center press");
    drag_to(cx, held + point(px(20.0), px(0.0)));
    drag_to(cx, held + point(px(20.5), px(0.0)));
    assert_eq!(slid.changes(), [single(60.0)]);
    let_go(cx, held, MouseButton::Left);
    assert_eq!(slid.ends(), [single(60.0)]);
}

#[gpui::test]
fn the_first_movement_picks_one_of_two_thumbs_at_one_value(cx: &mut TestAppContext) {
    let range = SliderValue::Range;
    for at in [0.0, 50.0, 100.0] {
        for by in [-10.0, 10.0] {
            let to = at + by;
            if !(0.0..=100.0).contains(&to) {
                continue;
            }
            let slid = Slid::default();
            let cx = mount_slider(cx, range(at, at), &slid, |slider| slider);
            press_at(cx, on_track(at));
            drag_to(cx, on_track(to));
            let moved = range(at.min(to), at.max(to));
            assert_eq!(slid.changes(), [moved], "from {at} to {to}");
            let focused = if by < 0.0 { "Minimum" } else { "Maximum" };
            assert_eq!(focused_node(cx), Some(format!("{focused} value")));
            // Back past the other thumb, which takes over.
            let back = at - by;
            if (0.0..=100.0).contains(&back) {
                drag_to(cx, on_track(back));
                assert_eq!(slid.changes(), [range(at.min(back), at.max(back))]);
            }
            let_go(cx, on_track(at), MouseButton::Left);
        }
    }
}

#[gpui::test]
fn a_press_on_a_mark_lands_on_a_step_and_drags(cx: &mut TestAppContext) {
    let slid = Slid::default();
    let single = SliderValue::Single;
    let cx = mount_slider(cx, single(50.0), &slid, |slider| {
        let mark = SliderMark::new(22.0).label("Around twenty-two");
        slider.step(10.0).marks([mark])
    });
    // On the label's far end, below the track.
    let label = on_track(22.0) + point(px(30.0), px(24.0));
    press_at(cx, label);
    drag_to(cx, label + point(px(1.0), px(0.0)));
    assert_eq!(slid.changes(), [single(20.0)]);
    drag_to(cx, on_track(71.0));
    assert_eq!(slid.changes(), [single(70.0)]);
    let_go(cx, on_track(71.0), MouseButton::Left);
    assert_eq!(slid.ends(), [single(70.0)]);
}

#[gpui::test]
fn screen_readers_find_one_slider_for_each_thumb(cx: &mut TestAppContext) {
    let slid = Slid::default();
    let cx = mount_slider(cx, SliderValue::Range(20.0, 80.0), &slid, |slider| {
        slider.format_value(|value| format!("${value}").into())
    });
    let sliders = nodes_with_role(cx, "Slider");
    assert_eq!(sliders.len(), 2, "{sliders:?}");
    let groups = nodes_with_role(cx, "Group");
    assert!(groups.iter().any(|group| group["label"] == "Price"));
    let node = written_node(cx, "Maximum value");
    assert_eq!(node.value(), Some("$80"));
    assert_eq!(node.numeric_value(), Some(80.0));
}

#[gpui::test]
fn slider_value_tooltip_opens_on_focus_and_closes_on_escape(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .pt(px(80.0))
            .child(
                Slider::new("tip-slider", "Level")
                    .value(42.0)
                    .width(px(200.0)),
            )
            .into_any_element()
    });
    cx.update(|_, cx| cx.set_reduce_motion(true));
    assert!(tooltip_surface(cx).is_none());

    press(cx, "tab");
    // Draw once more so Tooltip paints after measuring its trigger bounds.
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        tooltip_surface(cx).is_some(),
        "value tooltip opens when thumb receives keyboard focus"
    );

    press(cx, "escape");
    assert!(
        tooltip_surface(cx).is_none(),
        "Escape dismisses the focused value tooltip"
    );
}

#[gpui::test]
fn disabled_slider_refuses_keys_and_shows_disabled_message_on_focus(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(50.0_f32));
    let cx = mount_in_root(cx, {
        let value = value.clone();
        move || {
            let v = value.clone();
            div()
                .pt(px(80.0))
                .child(
                    Slider::new("locked", "Locked")
                        .value(value.get())
                        .disabled(true)
                        .disabled_message("Locked while sharing")
                        .width(px(200.0))
                        .on_change(move |next, _, _| v.set(next.end())),
                )
                .into_any_element()
        }
    });
    cx.update(|_, cx| cx.set_reduce_motion(true));

    press(cx, "tab");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        tooltip_surface(cx).is_some(),
        "disabled_message tooltip opens on keyboard focus"
    );

    press(cx, "right");
    assert_eq!(value.get(), 50.0, "disabled slider ignores arrow keys");
}
#[gpui::test]
fn table_sort_header_cycles_and_supports_shift_multi_sort(cx: &mut TestAppContext) {
    let sort = Rc::new(RefCell::new(Vec::<TableSortEntry>::new()));
    let cx = mount_in_root(cx, {
        let sort = sort.clone();
        move || {
            let current = sort.borrow().clone();
            let s = sort.clone();
            div()
                .w(px(300.0))
                .child(
                    Table::new("sort-tbl")
                        .columns([
                            TableColumn::new("name", "Name")
                                .width(ColumnWidth::pixel(150.0))
                                .sortable(true),
                            TableColumn::new("role", "Role")
                                .width(ColumnWidth::pixel(150.0))
                                .sortable(true),
                        ])
                        .sort(current)
                        .multi_sort(true)
                        .on_sort_change(move |next, _, _| {
                            *s.borrow_mut() = next.to_vec();
                        })
                        .rows([TableRow::new("r1")
                            .cells([TableCell::text("Ada"), TableCell::text("Engineer")])]),
                )
                .into_any_element()
        }
    });

    // Clicking the first sortable header cycles: none -> ascending -> descending -> none.
    click(cx, 40.0, 18.0);
    assert_eq!(
        *sort.borrow(),
        vec![TableSortEntry::ascending("name")],
        "first click sorts ascending"
    );

    click(cx, 40.0, 18.0);
    assert_eq!(
        *sort.borrow(),
        vec![TableSortEntry::descending("name")],
        "second click flips to descending"
    );

    // Shift-clicking the second sortable header appends a secondary sort key.
    cx.simulate_mouse_move(point(px(200.0), px(18.0)), None, Modifiers::shift());
    cx.simulate_mouse_down(
        point(px(200.0), px(18.0)),
        MouseButton::Left,
        Modifiers::shift(),
    );
    cx.simulate_mouse_up(
        point(px(200.0), px(18.0)),
        MouseButton::Left,
        Modifiers::shift(),
    );
    cx.run_until_parked();
    assert_eq!(
        *sort.borrow(),
        vec![
            TableSortEntry::descending("name"),
            TableSortEntry::ascending("role"),
        ],
        "shift-click adds a secondary sort entry"
    );

    // Plain click on "name" clears multi-sort and transitions descending -> unsorted.
    click(cx, 40.0, 18.0);
    assert!(
        sort.borrow().is_empty(),
        "third click clears sort when allow_unsorted"
    );

    // A press on a label sorts without focusing anything; the Sort buttons
    // are the tab stops. Tab reaches "name"'s, and Enter steps its cycle.
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(*sort.borrow(), vec![TableSortEntry::ascending("name")]);

    // A click on a Sort button sorts once, not once for the button and
    // again for the label row around it.
    let button = cx.update(|window, _| window.find_all_by_role(Role::Button)[1].bounds());
    let center = button.center();
    click(cx, center.x.into(), center.y.into());
    assert_eq!(*sort.borrow(), vec![TableSortEntry::ascending("role")]);
}

#[gpui::test]
fn table_selection_checkboxes_report_row_and_select_all_changes(cx: &mut TestAppContext) {
    let selected = Rc::new(RefCell::new(Vec::<SharedString>::new()));
    let cx = mount_in_root(cx, {
        let selected = selected.clone();
        move || {
            let sel_now = selected.borrow().clone();
            let s_row = selected.clone();
            let s_all = selected.clone();
            div()
                .w(px(320.0))
                .child(
                    Table::new("sel-tbl")
                        .selectable(true)
                        .columns([TableColumn::new("name", "Name")])
                        .on_select_row(move |(key, next), _, _| {
                            let mut v = s_row.borrow_mut();
                            if *next {
                                if !v.contains(key) {
                                    v.push(key.clone());
                                }
                            } else {
                                v.retain(|k| k != key);
                            }
                        })
                        .on_select_all(move |next_all, _, _| {
                            let mut v = s_all.borrow_mut();
                            if *next_all {
                                *v = vec!["r1".into(), "r2".into()];
                            } else {
                                v.clear();
                            }
                        })
                        .rows([
                            TableRow::new("r1")
                                .selected(sel_now.iter().any(|k| k == "r1"))
                                .cells([TableCell::text("Ada")]),
                            TableRow::new("r2")
                                .selected(sel_now.iter().any(|k| k == "r2"))
                                .cells([TableCell::text("Alan")]),
                        ]),
                )
                .into_any_element()
        }
    });

    // First body row's checkbox sits inside the leading 36px selection column (y ~ 55px).
    click(cx, 18.0, 55.0);
    assert_eq!(*selected.borrow(), vec![SharedString::from("r1")]);

    // Header select-all checkbox sits at (18, 18) and selects every row.
    click(cx, 18.0, 18.0);
    assert_eq!(
        *selected.borrow(),
        vec![SharedString::from("r1"), SharedString::from("r2")]
    );

    // Clicking select-all again when all rows are selected clears selection.
    click(cx, 18.0, 18.0);
    assert!(selected.borrow().is_empty());
}

#[gpui::test]
fn virtual_table_rows_look_like_the_others(cx: &mut TestAppContext) {
    let columns = || ["a", "b", "c"].map(|key| TableColumn::new(key, key));
    let row = |i: usize| {
        let row = TableRow::new(format!("row-{i}"))
            // Tests paint no text: a box of its own width tells a row.
            .cell(TableCell::new(
                div().w(px(i as f32 / 2.0)).h(px(8.0)).bg(gpui::red()),
            ))
            .cell(format!("Row {i}"))
            .cell(TableCell::new(div().size(px(6.0)).bg(gpui::blue())))
            .selected(i % 5 == 3)
            .label(format!("Row {i}"));
        if i % 7 == 2 {
            row.status(TableRowStatus::Success)
        } else {
            row
        }
    };
    let styles: [(&str, Rc<dyn Fn(Table) -> AnyElement>); 6] = [
        (
            "plain",
            Rc::new(move |table| table.columns(columns()).into_any_element()),
        ),
        (
            "striped, no dividers",
            Rc::new(move |table| {
                table
                    .columns(columns())
                    .dividers(TableDividers::None)
                    .striped(true)
                    .into_any_element()
            }),
        ),
        (
            "grid, no header",
            Rc::new(|table| table.dividers(TableDividers::Grid).into_any_element()),
        ),
        (
            "in a card",
            Rc::new(move |table| {
                let table = table
                    .columns(columns())
                    .density(TableDensity::Compact)
                    .selectable(true)
                    .active_columns(["c", "a"]);
                Card::new().child(table).into_any_element()
            }),
        ),
        (
            "in a card, no header",
            Rc::new(|table| Card::new().child(table).into_any_element()),
        ),
        (
            "sticky",
            Rc::new(move |table| {
                table
                    .columns(columns().map(|column| column.width(ColumnWidth::pixel(180.0))))
                    .striped(true)
                    .sticky_start_columns(["a"])
                    .sticky_end_columns(["c"])
                    .into_any_element()
            }),
        ),
    ];
    let handle = ScrollHandle::new();
    let (style, is_virtual) = (
        Rc::new(RefCell::new(styles[0].1.clone())),
        Rc::new(Cell::new(false)),
    );
    let cx = mount(cx, {
        let (handle, style, is_virtual) = (handle.clone(), style.clone(), is_virtual.clone());
        move || {
            let table = Table::new("rows")
                .text_overflow(TableTextOverflow::Truncate)
                .status_column(true);
            let table = if is_virtual.get() {
                table
                    .virtual_rows(120, move |i, _, _| row(i))
                    .some_selected(true)
            } else {
                table.rows((0..120).map(row))
            };
            scrolled(&handle, style.borrow()(table))
        }
    });
    for (name, build) in styles {
        *style.borrow_mut() = build;
        assert_virtual_rows_match(name, cx, &handle, &is_virtual);
    }
}

#[gpui::test]
fn a_virtual_table_builds_the_rows_in_view_and_the_focused_one(cx: &mut TestAppContext) {
    let (handle, built) = (ScrollHandle::new(), Rc::new(RefCell::new(BTreeSet::new())));
    let picks = Rc::new(RefCell::new(Vec::<String>::new()));
    let all = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let (handle, built) = (handle.clone(), built.clone());
        let (picks, all) = (picks.clone(), all.clone());
        move || {
            let (built, picks) = (built.clone(), picks.clone());
            let (is_all, all) = (all.get(), all.clone());
            let table = Table::new("rows")
                .columns([TableColumn::new("name", "Name")])
                .all_selected(is_all)
                .on_select_all(move |next, _, _| all.set(*next))
                .on_select_row(move |(key, _), _, _| picks.borrow_mut().push(key.to_string()))
                .virtual_rows(10_000, move |i, _, _| {
                    built.borrow_mut().insert(i);
                    TableRow::new(i.to_string()).cell(format!("Row {i}"))
                });
            scrolled(&handle, table)
        }
    });
    let frame = |cx: &mut VisualTestContext| {
        built.borrow_mut().clear();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        built.borrow().iter().copied().collect::<Vec<_>>()
    };
    let rows = frame(cx);
    assert_eq!(rows[0], 0);
    assert!(rows.len() < 12, "{rows:?}");

    // The select-all box shows the state it is given.
    click(cx, 18.0, 18.0);
    assert!(all.get());
    frame(cx);
    click(cx, 18.0, 18.0);
    assert!(!all.get());

    // Tab goes on to the rows' own boxes, past the view, which follows.
    for _ in 0..30 {
        press(cx, "tab");
    }
    press(cx, "space");
    assert_eq!(*picks.borrow(), ["29"]);
    assert!(handle.offset().y < px(0.0), "the view followed the focus");

    // The focused row stays, and works, however far it is scrolled.
    handle.set_offset(point(px(0.0), px(-100_000.0)));
    let rows = frame(cx);
    // The first row is built to measure the others by.
    assert_eq!(rows[..2], [0, 29]);
    assert!(rows[2] > 1000 && rows.len() < 20, "{rows:?}");
    press(cx, "space");
    assert_eq!(*picks.borrow(), ["29", "29"]);

    // A click reaches the row under the pointer.
    handle.set_offset(point(px(0.0), px(-100_000.0)));
    let rows = frame(cx);
    let height = f32::from(handle.max_offset().y + px(200.0)) / 10_000.0;
    let row = |y: f32| ((100_000.0 + y) / height) as usize;
    assert!(rows.contains(&row(100.0)));
    click(cx, 18.0, 100.0);
    let clicked: usize = picks.borrow().last().unwrap().parse().unwrap();
    assert!(
        clicked.abs_diff(row(100.0)) <= 1,
        "{clicked}, {}",
        row(100.0)
    );
}

#[gpui::test]
fn a_table_of_uneven_rows_builds_all_its_virtual_rows(cx: &mut TestAppContext) {
    fn row(i: usize) -> TableRow {
        let marker = div().w(px(i as f32)).h(px(8.0)).bg(gpui::red());
        TableRow::new(i.to_string()).cell(TableCell::new(marker))
    }
    type Kind = (&'static str, fn(Table) -> Table, fn(usize) -> TableRow);
    let kinds: [Kind; 3] = [
        (
            "expandable",
            |table| table.expandable(true),
            |i| {
                let detail = div().w(px(50.0)).h(px(50.0)).bg(gpui::blue());
                // The first row alone does not tell it is one.
                if i == 1 {
                    row(i).expanded(true).detail(detail)
                } else {
                    row(i)
                }
            },
        ),
        (
            "grouped",
            |table| table,
            |i| row(i).group(if i.is_multiple_of(2) { "even" } else { "odd" }),
        ),
        (
            "nested",
            |table| {
                table
                    .on_toggle_tree_row(|_, _, _| {})
                    .expanded_tree_rows(["1"])
            },
            |i| {
                if i == 1 {
                    row(i).sub_rows([row(200)])
                } else {
                    row(i)
                }
            },
        ),
    ];
    let handle = ScrollHandle::new();
    let (kind, is_virtual) = (Rc::new(Cell::new(kinds[0])), Rc::new(Cell::new(false)));
    let cx = mount(cx, {
        let (handle, kind, is_virtual) = (handle.clone(), kind.clone(), is_virtual.clone());
        move || {
            let (_, build, row) = kind.get();
            let table = Table::new("rows").columns([TableColumn::new("name", "Name")]);
            let table = if is_virtual.get() {
                table.virtual_rows(60, move |i, _, _| row(i))
            } else {
                table.rows((0..60).map(row))
            };
            scrolled(&handle, build(table))
        }
    });
    for now in kinds {
        kind.set(now);
        assert_virtual_rows_match(now.0, cx, &handle, &is_virtual);
    }
}

#[gpui::test]
fn a_virtual_table_with_no_rows_shows_its_empty_state(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    mount(cx, {
        let painted = painted.clone();
        move || {
            let painted = painted.clone();
            Table::new("rows")
                .columns([TableColumn::new("name", "Name")])
                .virtual_rows(0, |_, _, _| unreachable!())
                .empty_state(gpui_asterism::canvas(
                    move |_, _, _| painted.set(true),
                    |_, _, _, _| {},
                ))
                .into_any_element()
        }
    });
    assert!(painted.get());
}

#[gpui::test]
fn table_expansion_toggle_reports_expand_and_shows_detail(cx: &mut TestAppContext) {
    let expanded = Rc::new(Cell::new(false));
    let detail_painted = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let expanded = expanded.clone();
        let detail_painted = detail_painted.clone();
        move || {
            let exp = expanded.clone();
            let painted = detail_painted.clone();
            let is_exp = expanded.get();
            div()
                .w(px(320.0))
                .child(
                    Table::new("exp-tbl")
                        .expandable(true)
                        .columns([TableColumn::new("name", "Name")])
                        .on_toggle_expand(move |(_key, next), _, _| {
                            exp.set(*next);
                        })
                        .rows([TableRow::new("r1")
                            .expanded(is_exp)
                            .detail(
                                div()
                                    .on_children_prepainted(move |_, _, _| painted.set(true))
                                    .child(Text::new("Row detail body")),
                            )
                            .cells([TableCell::text("Ada")])]),
                )
                .into_any_element()
        }
    });

    assert!(!expanded.get());
    assert!(!detail_painted.get(), "detail is hidden while collapsed");

    // Expansion chevron button sits in the leading 40px column on row 1 (y ~ 55px).
    click(cx, 20.0, 55.0);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(expanded.get(), "clicking chevron toggles row expanded");
    assert!(detail_painted.get(), "detail panel renders once expanded");
}

#[gpui::test]
fn a_table_tells_screen_readers_its_text_sort_and_status(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        Table::new("people")
            .columns([
                TableColumn::new("name", "Name").sortable(true),
                TableColumn::with_header("role", Text::new("Role")).sortable(true),
            ])
            .sort([TableSortEntry::ascending("name")])
            .on_sort_change(|_, _, _| {})
            .on_toggle_expand(|_, _, _| {})
            .rows([TableRow::new("ada")
                .label("Ada")
                .status(TableRowStatus::Warning)
                .status_label("Needs review")
                .detail("Wrote the first program")
                .cells([TableCell::text("Ada"), TableCell::text("Engineer")])])
            .into_any_element()
    });
    let labels = |nodes: Vec<serde_json::Value>| -> Vec<String> {
        let label = |node: &serde_json::Value| node["label"].as_str().map(str::to_owned);
        let mut labels: Vec<_> = nodes.iter().filter_map(label).collect();
        labels.sort();
        labels
    };
    assert_eq!(labels(nodes_with_role(cx, "ColumnHeader")), ["Name"]);
    assert_eq!(labels(nodes_with_role(cx, "Cell")), ["Ada", "Engineer"]);
    assert_eq!(labels(nodes_with_role(cx, "Image")), ["Needs review"]);
    let hidden = nodes_with_role(cx, "Label");
    for name in ["Row expansion", "Row status", "Role"] {
        assert!(hidden.iter().any(|node| node["value"] == name), "{name}");
    }

    let buttons = nodes_with_role(cx, "Button");
    let button = |name: &str| buttons.iter().find(|node| node["label"] == name).unwrap();
    assert_eq!(button("Expand Ada")["expanded"], false);
    assert_eq!(button("Name")["description"], "Sort descending");
    assert_eq!(button("Role")["description"], "Sort ascending");
    assert_eq!(
        written_node(cx, "Name").sort_direction(),
        Some(gpui::accesskit::SortDirection::Ascending)
    );
}

#[gpui::test]
fn table_cells_keep_the_style_of_their_text(cx: &mut TestAppContext) {
    let table = || {
        let red = Text::new("Late").bg(gpui::red());
        Table::new("orders")
            .columns([TableColumn::new("state", "State")])
            .rows([TableRow::new("1").cell(TableCell::new(red))])
            .into_any_element()
    };
    let cx = mount_in_root(cx, table);
    assert!(paints(cx, gpui::red()));
}

#[gpui::test]
fn rows_steps_and_times_name_themselves(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(
                List::new("files")
                    .item(ListItem::new("a", "Notes").description("Edited today"))
                    .item(
                        ListItem::new("b", "Photos")
                            .description("12 items")
                            .on_click(|_, _, _| {}),
                    ),
            )
            .child(
                Stepper::new("steps", 1)
                    .step(Step::new("Cart"))
                    .step(Step::new("Payment").description("Card details"))
                    .step(Step::new("Gift").optional(true)),
            )
            .child(
                Stepper::new("buttons", 0)
                    .step(Step::new("Address"))
                    .step(Step::new("Delivery").description("Where to").optional(true))
                    .on_step_click(|_, _, _| {}),
            )
            .child(
                MetadataList::new("details")
                    .max_items(1)
                    .item(MetadataListItem::new("Size").child("2 MB"))
                    .item(MetadataListItem::new("Kind").child("Image")),
            )
            .into_any_element()
    });
    let nodes = accessibility_nodes(cx);
    let said = |name: &str| {
        let node = nodes.iter().find(|(label, _)| label == name);
        node.unwrap_or_else(|| panic!("no {name}: {nodes:?}"))
            .1
            .clone()
            .unwrap_or_default()
    };
    assert_eq!(said("Notes"), "Edited today");
    assert_eq!(said("Photos"), "12 items");
    assert_eq!(said("Cart"), "completed");
    assert_eq!(said("Payment"), "Card details");
    assert_eq!(said("Gift"), "Optional");
    assert_eq!(said("Go to step 2: Delivery"), "Optional, Where to");
    assert_eq!(said("Show more"), "");
}

#[gpui::test]
fn table_group_headings_collapse_by_click_and_keyboard(cx: &mut TestAppContext) {
    let collapsed = Rc::new(RefCell::new(Vec::<SharedString>::new()));
    let painted = Rc::new(Cell::new(0_usize));
    let cx = mount_in_root(cx, {
        let collapsed = collapsed.clone();
        let painted = painted.clone();
        move || {
            painted.set(0);
            let toggle = collapsed.clone();
            let row = |key: &'static str, team: &'static str| {
                let painted = painted.clone();
                TableRow::new(key).group(team).cell(TableCell::new(
                    div()
                        .on_children_prepainted(move |_, _, _| painted.set(painted.get() + 1))
                        .child(key),
                ))
            };
            div()
                .w(px(300.0))
                .child(
                    Table::new("grouped-tbl")
                        .columns([TableColumn::new("name", "Name")])
                        .rows([
                            row("ada", "Core"),
                            row("alan", "Research"),
                            row("grace", "Core"),
                        ])
                        .collapsed_groups(collapsed.borrow().clone())
                        .on_toggle_group(move |group, window, _| {
                            let mut groups = toggle.borrow_mut();
                            match groups.iter().position(|g| g == group) {
                                Some(i) => {
                                    groups.remove(i);
                                }
                                None => groups.push(group.clone()),
                            }
                            window.refresh();
                        }),
                )
                .into_any_element()
        }
    });
    assert_eq!(painted.get(), 3);

    // The first heading ("Core") sits under the column header; a click
    // anywhere on it collapses the group.
    click(cx, 200.0, 55.0);
    assert_eq!(*collapsed.borrow(), ["Core"]);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(painted.get(), 1, "only the Research row shows");

    // Its chevron is the first stop; Enter opens the group again.
    press(cx, "tab");
    press(cx, "enter");
    assert!(collapsed.borrow().is_empty());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(painted.get(), 3);
}
#[gpui::test]
fn table_tree_rows_expand_by_expander_keyboard_row_click_and_expand_all(cx: &mut TestAppContext) {
    let expanded = Rc::new(RefCell::new(Vec::<SharedString>::new()));
    let painted = Rc::new(RefCell::new(Vec::<&'static str>::new()));
    let cx = mount_in_root(cx, {
        let expanded = expanded.clone();
        let painted = painted.clone();
        move || {
            painted.borrow_mut().clear();
            let row = |key: &'static str| {
                let painted = painted.clone();
                TableRow::new(key).cell(TableCell::new(
                    div()
                        .on_children_prepainted(move |_, _, _| painted.borrow_mut().push(key))
                        .child(key),
                ))
            };
            let (toggle, all) = (expanded.clone(), expanded.clone());
            div()
                .w(px(300.0))
                .child(
                    Table::new("tree-tbl")
                        .columns([TableColumn::new("name", "Name")])
                        .rows([
                            row("src").sub_rows([row("lib"), row("main")]),
                            row("docs").sub_rows([row("guide")]),
                        ])
                        .expanded_tree_rows(expanded.borrow().clone())
                        .tree_row_click(true)
                        .on_toggle_tree_row(move |(key, open), window, _| {
                            let mut keys = toggle.borrow_mut();
                            keys.retain(|k| k != key);
                            if *open {
                                keys.push(key.clone());
                            }
                            window.refresh();
                        })
                        .on_expand_all_tree_rows(move |next, window, _| {
                            *all.borrow_mut() = next.to_vec();
                            window.refresh();
                        }),
                )
                .into_any_element()
        }
    });
    let shown = |painted: &Rc<RefCell<Vec<&'static str>>>| painted.borrow().clone();
    assert_eq!(shown(&painted), ["src", "docs"]);

    // The first row's expander sits at the cell's start (y ~ 61).
    click(cx, 24.0, 61.0);
    assert_eq!(*expanded.borrow(), ["src"]);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(shown(&painted), ["src", "lib", "main", "docs"]);

    // A click anywhere else on an expandable row toggles it too.
    click(cx, 250.0, 61.0);
    assert!(expanded.borrow().is_empty());
    cx.update(|window, cx| window.draw(cx).clear(cx));

    // The click focused the first expander; the header's expand-all toggle
    // is the stop before it, and Enter there opens every expandable row.
    press(cx, "shift-tab");
    press(cx, "enter");
    assert_eq!(*expanded.borrow(), ["src", "docs"]);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(shown(&painted), ["src", "lib", "main", "docs", "guide"]);
    press(cx, "enter");
    assert!(expanded.borrow().is_empty());
}

/// A table of `rows` offering "Load more" while fewer than four show; each
/// press appends two rows and counts in `loads`. The end of its rows coming
/// into view asks for nothing here.
fn load_more_table(
    rows: &Rc<RefCell<Vec<String>>>,
    loads: &Rc<Cell<usize>>,
    loading: bool,
    grouped: bool,
) -> AnyElement {
    let (rows_out, loads) = (rows.clone(), loads.clone());
    let shown = rows.borrow().clone();
    div()
        .w(px(300.0))
        .child(
            Table::new("load-tbl")
                .columns([TableColumn::new("name", "Name")])
                .rows(shown.iter().map(|key| {
                    let row = TableRow::new(key.clone()).cell(key.clone());
                    if grouped { row.group("all") } else { row }
                }))
                .has_more(shown.len() < 4)
                .loading_more(loading)
                .on_load_more(move |trigger, window, _| {
                    if *trigger != TableLoadTrigger::Button {
                        return;
                    }
                    loads.set(loads.get() + 1);
                    let mut rows = rows_out.borrow_mut();
                    let next = rows.len();
                    rows.extend([format!("row {next}"), format!("row {}", next + 1)]);
                    window.refresh();
                }),
        )
        .into_any_element()
}

#[gpui::test]
fn table_load_more_appends_a_batch_until_exhausted(cx: &mut TestAppContext) {
    let rows = Rc::new(RefCell::new(vec!["row 0".to_owned(), "row 1".to_owned()]));
    let loads = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let (rows, loads) = (rows.clone(), loads.clone());
        move || load_more_table(&rows, &loads, false, false)
    });
    // The button is the table's only tab stop.
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(loads.get(), 1);
    assert_eq!(rows.borrow().len(), 4);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // Four rows: no more to load, so the button is gone.
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(loads.get(), 1);
}

#[gpui::test]
fn a_table_asks_for_more_once_its_end_is_in_view(cx: &mut TestAppContext) {
    let count = Rc::new(Cell::new(20));
    let asked = Rc::new(RefCell::new(Vec::new()));
    let scroll = ScrollHandle::new();
    let cx =
        mount_in_root(cx, {
            let (count, asked, scroll) = (count.clone(), asked.clone(), scroll.clone());
            move || {
                let (rows, asked) = (count.get(), asked.clone());
                div()
                    .id("area")
                    .h(px(200.0))
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .child(
                        Table::new("table")
                            .columns([TableColumn::new("name", "Name")])
                            .rows((0..rows).map(|i| {
                                TableRow::new(format!("row {i}")).cell(format!("row {i}"))
                            }))
                            .has_more(rows < 60)
                            .on_load_more(move |trigger, _, _| {
                                asked.borrow_mut().push((*trigger, rows));
                            }),
                    )
                    .into_any_element()
            }
        });
    let to_end = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            scroll.scroll_to_bottom();
            window.refresh();
        });
        settle(cx);
        settle(cx);
    };
    settle(cx);
    assert!(asked.borrow().is_empty(), "the end is out of view");

    to_end(cx);
    let first = (TableLoadTrigger::EndInView, 20);
    assert_eq!(*asked.borrow(), [first]);
    to_end(cx);
    assert_eq!(
        *asked.borrow(),
        [first],
        "nothing came: it is up to the button"
    );

    count.set(40);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(*asked.borrow(), [first], "the new rows moved the end away");
    to_end(cx);
    assert_eq!(asked.borrow()[1..], [(TableLoadTrigger::EndInView, 40)]);

    count.set(60);
    to_end(cx);
    assert_eq!(asked.borrow().len(), 2, "all the rows are here");
}

#[gpui::test]
fn the_last_batch_keeps_the_place_of_a_focused_load_more_button(cx: &mut TestAppContext) {
    let rows = Rc::new(RefCell::new(vec!["row 0".to_owned(), "row 1".to_owned()]));
    let loads = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let loads = loads.clone();
        move || {
            div()
                .child(Button::new("before", "Before"))
                .child(load_more_table(&rows, &loads, false, false))
                .child(Button::new("after", "After"))
                .into_any_element()
        }
    });
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(loads.get(), 1);
    settle(cx);
    press_settled(cx, "tab");
    assert_eq!(focused_label(cx).as_deref(), Some("After"));
}

/// The button centers under the whole table, and stops at the edge of what
/// shows of it.
#[gpui::test]
fn table_load_more_stays_in_view_while_scrolled_sideways(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .w(px(200.0))
            .child(
                Table::new("wide-tbl")
                    .columns(
                        ["a", "b", "c", "d", "e", "f"]
                            .map(|key| TableColumn::new(key, key).width(ColumnWidth::pixel(100.0))),
                    )
                    .rows([TableRow::new("r").cells(["1", "2", "3", "4", "5", "6"])])
                    .has_more(true)
                    .on_load_more(|_, _, _| {}),
            )
            .into_any_element()
    });
    let mut sides = |dx: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(100.0), px(20.0)),
            delta: ScrollDelta::Pixels(point(px(dx), px(0.0))),
            ..Default::default()
        });
        settle(cx);
        let bounds = cx.update(|window, _| window.find_by_label("Load more").bounds());
        (f32::from(bounds.left()), f32::from(bounds.right()))
    };
    assert_eq!(sides(0.0).1, 200.0, "at the end edge");
    // The table's middle is in the middle of what shows.
    let (left, right) = sides(-200.0);
    assert!(
        ((left + right) / 2.0 - 100.0).abs() <= 1.0,
        "{left}..{right}"
    );
    assert_eq!(sides(-200.0).0, 0.0, "at the start edge");
}

#[gpui::test]
fn table_load_more_waits_while_loading(cx: &mut TestAppContext) {
    let rows = Rc::new(RefCell::new(vec!["row 0".to_owned()]));
    let loads = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let loads = loads.clone();
        move || load_more_table(&rows, &loads, true, false)
    });
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(loads.get(), 0);
}

#[gpui::test]
fn table_load_more_is_not_offered_for_grouped_rows(cx: &mut TestAppContext) {
    let rows = Rc::new(RefCell::new(vec!["row 0".to_owned()]));
    let loads = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let loads = loads.clone();
        move || load_more_table(&rows, &loads, false, true)
    });
    // The group header's chevron is the first tab stop; the next would be
    // the button, were it offered.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(loads.get(), 0);
}

/// A 300px table of three flexible columns whose widths the app keeps,
/// merging each resize it reports.
fn resize_table(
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

fn widths_of(widths: &Rc<RefCell<Vec<(SharedString, f32)>>>) -> Vec<(String, f32)> {
    let mut out: Vec<(String, f32)> = widths
        .borrow()
        .iter()
        .map(|(k, w)| (k.to_string(), w.round()))
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[gpui::test]
fn table_column_resize_keys_trade_width_with_the_next_column(cx: &mut TestAppContext) {
    let widths = Rc::new(RefCell::new(Vec::new()));
    let reports = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (widths, reports) = (widths.clone(), reports.clone());
        move || resize_table(&widths, &reports)
    });
    let ab = |a: f32, b: f32| vec![("a".to_owned(), a), ("b".to_owned(), b)];
    // The first separator is A's; a proportional column hands the resize
    // to B, and the last column, C, is never reported.
    press(cx, "tab");
    press(cx, "right");
    assert_eq!(widths_of(&widths), ab(110.0, 90.0));
    // Shift takes 50px, but B stops at its 60px floor.
    press(cx, "shift-right");
    assert_eq!(widths_of(&widths), ab(140.0, 60.0));
    // Home takes A to its floor.
    press(cx, "home");
    assert_eq!(widths_of(&widths), ab(60.0, 140.0));
    // Unbounded, End does nothing; nor do keys a separator does not own.
    let count = reports.borrow().len();
    press(cx, "end");
    press(cx, "ctrl-right");
    press(cx, "up");
    assert_eq!(reports.borrow().len(), count);
}

#[gpui::test]
fn table_column_resize_has_no_handle_on_the_last_flexible_column(cx: &mut TestAppContext) {
    let widths = Rc::new(RefCell::new(Vec::new()));
    let reports = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let widths = widths.clone();
        move || resize_table(&widths, &reports)
    });
    // Two separators, A's and B's: the Tab after B's comes back to A's.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "left");
    assert_eq!(
        widths_of(&widths),
        vec![("a".to_owned(), 100.0), ("b".to_owned(), 90.0)]
    );
    press(cx, "tab");
    press(cx, "left");
    assert_eq!(
        widths_of(&widths),
        vec![("a".to_owned(), 90.0), ("b".to_owned(), 100.0)]
    );
}

#[gpui::test]
fn table_column_resize_drags_and_reports_on_release(cx: &mut TestAppContext) {
    let widths = Rc::new(RefCell::new(Vec::new()));
    let reports = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (widths, reports) = (widths.clone(), reports.clone());
        move || resize_table(&widths, &reports)
    });
    let left = Some(MouseButton::Left);
    let draw = |cx: &mut VisualTestContext| cx.update(|window, cx| window.draw(cx).clear(cx));

    // A's 8px strip ends on the boundary at x = 100; it reaches down the
    // whole table, so a body row's height down grabs it too.
    cx.simulate_mouse_move(point(px(97.0), px(50.0)), None, Modifiers::default());
    draw(cx);
    cx.simulate_mouse_down(
        point(px(97.0), px(50.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    draw(cx);
    cx.simulate_mouse_move(point(px(127.0), px(50.0)), left, Modifiers::default());
    draw(cx);
    // Nothing is reported until the release.
    assert!(reports.borrow().is_empty());
    cx.simulate_mouse_move(point(px(400.0), px(50.0)), left, Modifiers::default());
    draw(cx);
    cx.simulate_mouse_up(
        point(px(137.0), px(50.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    draw(cx);
    assert_eq!(reports.borrow().len(), 1);
    assert_eq!(
        widths_of(&widths),
        vec![("a".to_owned(), 140.0), ("b".to_owned(), 60.0)]
    );

    // Moving after the release changes nothing.
    cx.simulate_mouse_move(point(px(50.0), px(50.0)), None, Modifiers::default());
    draw(cx);
    assert_eq!(reports.borrow().len(), 1);
}

/// Columns scrolled under a still pointer show no resize hint until the
/// table settles.
#[gpui::test]
fn table_resize_hints_hide_while_it_scrolls_sideways(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .w(px(200.0))
            .child(
                Table::new("resize-wide")
                    .columns(
                        ["a", "b", "c", "d"]
                            .map(|key| TableColumn::new(key, key).width(ColumnWidth::pixel(100.0))),
                    )
                    .rows([TableRow::new("r").cells(["1", "2", "3", "4"])])
                    .on_column_resize_end(|_, _, _| {}),
            )
            .into_any_element()
    });
    // Whether a boundary shows the accent line of one the pointer is on.
    let hinted = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let accent = cx.tokens().color.accent.hsla();
            let quads = &window.rendered_scene().quads;
            quads
                .iter()
                .any(|q| q.background.as_solid() == Some(accent))
        })
    };
    cx.simulate_mouse_move(point(px(97.0), px(10.0)), None, Modifiers::default());
    assert!(hinted(cx));
    cx.simulate_event(ScrollEvent {
        position: point(px(97.0), px(10.0)),
        delta: ScrollDelta::Pixels(point(px(-100.0), px(0.0))),
        ..Default::default()
    });
    // B's strip is under the pointer now.
    cx.simulate_mouse_move(point(px(97.0), px(10.0)), None, Modifiers::default());
    assert!(!hinted(cx), "hidden while scrolling");
    wait(cx, 200);
    assert!(hinted(cx), "back at rest");
}

/// The farthest right edge painted, in logical pixels.
fn painted_right_edge(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .map(|q| (q.bounds.origin.x.0 + q.bounds.size.width.0) / scale)
            .fold(0.0, f32::max)
    })
}

#[gpui::test]
fn table_column_resize_leaves_a_non_resizable_column_its_width(cx: &mut TestAppContext) {
    // A 300px table: A and C resize, B does not. A and B start at 100px
    // and C flexes to the 100px left. Astryx's computeColumnWidths leaves
    // B out of its sum, so a drag hands B's width to C; this port measures
    // B's track and keeps it out of the remainder.
    let widths = Rc::new(RefCell::new(Vec::new()));
    let reports = Rc::new(RefCell::new(Vec::new()));
    let reports_out = reports.clone();
    let cx = mount_in_root(cx, move || {
        let kept_widths = widths.borrow().clone();
        let (widths, reports) = (widths.clone(), reports.clone());
        div()
            .w(px(300.0))
            .child(
                Table::new("resize-fixed-tbl")
                    .columns([
                        TableColumn::new("a", "A").width(ColumnWidth::pixel(100.0)),
                        TableColumn::new("b", "B")
                            .width(ColumnWidth::pixel(100.0))
                            .resizable(false),
                        TableColumn::new("c", "C"),
                    ])
                    .rows([TableRow::new("r").cells(["1", "2", "3"])])
                    .column_widths(kept_widths)
                    .on_column_resize_end(move |updates, window, _| {
                        reports.borrow_mut().push(updates.to_vec());
                        let mut kept = widths.borrow_mut();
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
    });
    let left = Some(MouseButton::Left);

    // Nothing paints past the table's 300px.
    assert!((painted_right_edge(cx) - 300.0).abs() <= 1.0);

    // Drag A's boundary 40px right.
    cx.simulate_mouse_down(
        point(px(97.0), px(50.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_mouse_move(point(px(137.0), px(50.0)), left, Modifiers::default());
    // A ends at 140px and C takes the 60px left after B's 100px, so the
    // rows still end at 300px; Astryx's sum would give C 160px and push
    // them 100px past the table.
    assert!((painted_right_edge(cx) - 300.0).abs() <= 1.0);

    // The release reports A only; C fills the rest and is never reported.
    cx.simulate_mouse_up(
        point(px(137.0), px(50.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        reports_out.borrow().as_slice(),
        [vec![("a".into(), 140.0)]].as_slice()
    );
    assert!((painted_right_edge(cx) - 300.0).abs() <= 1.0);
}
/// The lowest bottom edge painted under the harness's page, in logical
/// pixels.
fn painted_bottom_edge(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .skip(1)
            .map(|q| (q.bounds.origin.y.0 + q.bounds.size.height.0) / scale)
            .fold(0.0, f32::max)
    })
}

#[gpui::test]
fn pressing_a_resize_handle_keeps_a_proportional_fixed_column(cx: &mut TestAppContext) {
    // The gallery's shape: four proportional columns, the third not
    // resizable. Pressing the second one's handle freezes the resizable
    // columns; the third keeps its share, so no cell wraps and the rows
    // keep their height.
    let cx = mount_in_root(cx, move || {
        div()
            .w(px(300.0))
            .child(
                Table::new("resize-share-tbl")
                    .columns([
                        TableColumn::new("a", "A").width(ColumnWidth::proportional_min(1.0, 50.0)),
                        TableColumn::new("b", "B").width(ColumnWidth::proportional_min(1.0, 50.0)),
                        TableColumn::new("c", "Region")
                            .width(ColumnWidth::proportional_min(1.0, 50.0))
                            .resizable(false),
                        TableColumn::new("d", "D").width(ColumnWidth::proportional_min(1.0, 50.0)),
                    ])
                    .rows([TableRow::new("r").cells(["1", "2", "iad", "4"])])
                    .on_column_resize_end(|_, _, _| {}),
            )
            .into_any_element()
    });
    let before = painted_bottom_edge(cx);
    cx.simulate_mouse_down(
        point(px(147.0), px(10.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    let pressed = painted_bottom_edge(cx);
    assert!(
        (pressed - before).abs() <= 1.0,
        "rows grew from {before} to {pressed} on press"
    );
}

/// The tops and bottoms of the boxes the last frame filled with `color`, in
/// paint order, without drawing another frame.
fn filled_rows(cx: &mut VisualTestContext, color: gpui::Hsla) -> Vec<[f32; 2]> {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let scene = window.rendered_scene();
        scene
            .quads
            .iter()
            .filter(|q| q.background.as_solid() == Some(color))
            .map(|q| [q.bounds.top().0 / scale, q.bounds.bottom().0 / scale])
            .collect()
    })
}

#[gpui::test]
fn a_hovered_table_row_fills_up_to_its_divider(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .w(px(200.0))
            .child(
                Table::new("hover-tbl")
                    .hover(true)
                    .columns([TableColumn::new("a", "A")])
                    .rows(["1", "2", "3"].map(|key| TableRow::new(key).cells([key]))),
            )
            .into_any_element()
    });
    let color = cx.update(|_, cx| cx.tokens().color.overlay_hover.hsla());
    assert!(filled_rows(cx, color).is_empty());

    let hovered = |cx: &mut VisualTestContext, y: f32| {
        cx.simulate_mouse_move(point(px(100.0), px(y)), None, Modifiers::default());
        filled_rows(cx, color)
    };
    let first = hovered(cx, 55.0);
    let second = hovered(cx, 92.0);
    let ([[_, bottom]], [[top, _]]) = (first.as_slice(), second.as_slice()) else {
        panic!("one row fills at a time: {first:?}, then {second:?}");
    };
    assert_eq!(top - bottom, 1.0, "the divider between them stays clear");
    assert!(hovered(cx, 500.0).is_empty());
}

#[gpui::test]
fn a_table_group_heading_fills_under_half_of_its_dividers(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .w(px(200.0))
            .child(
                Table::new("group-tbl")
                    .columns([TableColumn::new("a", "A")])
                    .rows(["1", "2"].map(|key| TableRow::new(key).cells([key]).group("G"))),
            )
            .into_any_element()
    });
    let (fill, divider) = cx.update(|_, cx| {
        let color = &cx.tokens().color;
        (color.background_muted.hsla(), color.border.hsla())
    });
    let [[top, bottom]] = filled_rows(cx, fill)[..] else {
        panic!("one heading fills");
    };
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let quads = &window.rendered_scene().quads;
        let filled = quads
            .iter()
            .position(|q| q.background.as_solid() == Some(fill))
            .expect("the heading's fill");
        for edge in [top, bottom] {
            // GPUI draws a border on one side as a strip of its color.
            let over = quads
                .iter()
                .position(|q| {
                    let strip = q.bounds.intersect(&q.content_mask.bounds);
                    q.background.as_solid() == Some(divider)
                        && (strip.top().0 / scale - (edge - 0.5)).abs() < 0.01
                        && (strip.bottom().0 / scale - (edge + 0.5)).abs() < 0.01
                })
                .unwrap_or_else(|| panic!("no divider is centered on {edge}"));
            assert!(over > filled, "the divider at {edge} lies over the fill");
        }
    });
}

/// Where a pinned table paints its pinned cells' opaque bases (their left
/// edges, deduplicated) and its edge shadows (the gradient strips' left
/// edges), relative to the window.
fn sticky_paint(cx: &mut VisualTestContext) -> (Vec<f32>, Vec<f32>) {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let base = cx.tokens().color.background_card.hsla();
        let scene = window.rendered_scene();
        let mut bases: Vec<f32> = scene
            .quads
            .iter()
            .filter(|q| {
                q.background.as_solid() == Some(base)
                    && (q.bounds.size.width.0 / scale - 100.0).abs() < 0.5
            })
            .map(|q| (q.bounds.origin.x.0 / scale).round())
            .collect();
        bases.sort_by(f32::total_cmp);
        bases.dedup();
        let mut shadows: Vec<f32> = scene
            .quads
            .iter()
            .filter(|q| q.background.as_solid().is_none())
            .map(|q| (q.bounds.origin.x.0 / scale).round())
            .collect();
        shadows.sort_by(f32::total_cmp);
        shadows.dedup();
        (bases, shadows)
    })
}

#[gpui::test]
fn tab_goes_through_pinned_cells_in_column_order(cx: &mut TestAppContext) {
    let pressed = Rc::new(RefCell::new(Vec::new()));
    let record = pressed.clone();
    let cx = mount(cx, move || {
        let button = |id: &'static str| {
            let record = record.clone();
            Button::new(id, id).on_click(move |_, _, _| record.borrow_mut().push(id))
        };
        div()
            .w(px(200.0))
            .child(button("before"))
            .child(
                Table::new("sticky-tab")
                    .columns(
                        ["a", "b", "c"]
                            .map(|key| TableColumn::new(key, key).width(ColumnWidth::pixel(100.0))),
                    )
                    .rows([TableRow::new("r")
                        .cell(TableCell::new(button("a")))
                        .cell(TableCell::new(button("b")))
                        .cell(TableCell::new(button("c")))])
                    .sticky_start_columns(["a"])
                    .sticky_end_columns(["c"]),
            )
            .child(button("after"))
            .into_any_element()
    });
    let mut order = Vec::new();
    for _ in 0..8 {
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        pressed.borrow_mut().clear();
        press(cx, "enter");
        order.extend(pressed.borrow().iter().copied());
    }
    order.dedup();
    assert_eq!(order[..5], ["before", "a", "b", "c", "after"], "{order:?}");
}

#[gpui::test]
fn table_sticky_columns_stay_at_the_edges_while_scrolling(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .w(px(200.0))
            .child(
                Table::new("sticky-tbl")
                    .columns(
                        ["a", "b", "c", "d"]
                            .map(|key| TableColumn::new(key, key).width(ColumnWidth::pixel(100.0))),
                    )
                    .rows([TableRow::new("r").cells(["1", "2", "3", "4"])])
                    .sticky_start_columns(["a"])
                    .sticky_end_columns(["d"]),
            )
            .into_any_element()
    });
    let settle = |cx: &mut VisualTestContext| {
        // Past the shadows' 150ms fade.
        std::thread::sleep(std::time::Duration::from_millis(200));
        sticky_paint(cx)
    };
    let scroll = |cx: &mut VisualTestContext, dx: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(100.0), px(20.0)),
            delta: ScrollDelta::Pixels(point(px(dx), px(0.0))),
            ..Default::default()
        });
    };

    // At rest the end run is pinned over hidden columns; only its shadow
    // shows, on the scrolled side of its edge.
    assert_eq!(sticky_paint(cx), (vec![0.0, 100.0], vec![94.0]));

    // Scrolled partway, both runs keep to the edges and both cast shadows.
    scroll(cx, -50.0);
    assert_eq!(settle(cx), (vec![0.0, 100.0], vec![94.0, 100.0]));

    // At the end nothing hides past the end edge: its shadow fades out.
    scroll(cx, -500.0);
    assert_eq!(settle(cx), (vec![0.0, 100.0], vec![100.0]));

    // Back at the start, the start shadow goes too.
    scroll(cx, 500.0);
    assert_eq!(settle(cx), (vec![0.0, 100.0], vec![94.0]));
}

#[gpui::test]
fn table_inside_card_clips_bottom_row_to_card_inner_radii(cx: &mut TestAppContext) {
    let expanded = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let expanded = expanded.clone();
        move || {
            let is_exp = expanded.get();
            div()
                .w(px(300.0))
                .child(
                    Card::new().child(
                        Table::new("card-bleed-tbl")
                            .selectable(true)
                            .expandable(true)
                            .columns([TableColumn::new("name", "Name")])
                            .rows([
                                TableRow::new("r1").cells([TableCell::text("Ada")]),
                                TableRow::new("r2")
                                    .selected(true)
                                    .expanded(is_exp)
                                    .detail(Text::new("Detail"))
                                    .cells([TableCell::text("Grace")]),
                            ]),
                    ),
                )
                .into_any_element()
        }
    });

    // Selected last row sits inside the Card's border and inherits its inner bottom radii.
    let (scale, card_bounds, card_bw, card_rad, row_quad) = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let t = cx.tokens();
        let card_rad = t.radius.container;
        let card_bw = t.size.border_width;
        let scene = window.rendered_scene();
        let card = scene
            .quads
            .iter()
            .find(|q| {
                (q.corner_radii.bottom_left.0 / scale - card_rad).abs() < 0.5
                    && q.border_widths.bottom.0 > 0.0
            })
            .expect("card border quad");
        let row = scene
            .quads
            .iter()
            .filter(|q| {
                q.bounds.size.width.0 / scale > 200.0
                    && q.bounds.bottom().0 <= card.bounds.bottom().0
                    && q.bounds.top().0 > card.bounds.top().0
                    && q.border_widths.bottom.0 == 0.0
            })
            .max_by(|a, b| a.bounds.bottom().0.total_cmp(&b.bounds.bottom().0))
            .expect("selected last row fill quad");
        (scale, card.bounds, card_bw, card_rad, *row)
    });

    let inner_rad = (card_rad - card_bw).max(0.0);
    assert!(
        row_quad.bounds.left().0 / scale >= card_bounds.left().0 / scale + card_bw - 0.1,
        "row fill must stay inside card's left border"
    );
    assert!(
        row_quad.bounds.right().0 / scale <= card_bounds.right().0 / scale - card_bw + 0.1,
        "row fill must stay inside card's right border"
    );
    assert!(
        row_quad.bounds.bottom().0 / scale <= card_bounds.bottom().0 / scale - card_bw + 0.1,
        "row fill must stay inside card's bottom border"
    );
    assert!(
        (row_quad.corner_radii.bottom_left.0 / scale - inner_rad).abs() < 0.5
            && (row_quad.corner_radii.bottom_right.0 / scale - inner_rad).abs() < 0.5,
        "last row fill should round to card inner radius ({inner_rad}), got {:?}",
        row_quad.corner_radii
    );

    // Expanding the last row moves the bottom edge to the detail panel, so the
    // selected row above it drops its bottom rounding and the card grows below it.
    expanded.set(true);
    let (expanded_card_bottom, row_after) = cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let scene = window.rendered_scene();
        let card = scene
            .quads
            .iter()
            .find(|q| {
                (q.corner_radii.bottom_left.0 / scale - card_rad).abs() < 0.5
                    && q.border_widths.bottom.0 > 0.0
            })
            .expect("expanded card border quad");
        let row = scene
            .quads
            .iter()
            .filter(|q| {
                q.bounds.size.width.0 / scale > 200.0
                    && q.bounds.top().0 > card.bounds.top().0
                    && q.bounds.bottom().0 < card.bounds.bottom().0
                    && q.border_widths.bottom.0 == 0.0
            })
            .max_by(|a, b| a.bounds.bottom().0.total_cmp(&b.bounds.bottom().0))
            .expect("expanded selected row quad");
        (card.bounds.bottom().0 / scale, *row)
    });
    assert!(
        expanded_card_bottom > card_bounds.bottom().0 / scale + 20.0,
        "card should grow for the expanded detail panel"
    );
    assert!(
        row_after.corner_radii.bottom_left.0 == 0.0 && row_after.corner_radii.bottom_right.0 == 0.0,
        "expanded row above detail should have square bottom corners, got {:?}",
        row_after.corner_radii
    );
}

#[gpui::test]
fn an_overflowing_layout_content_settles(cx: &mut TestAppContext) {
    // The content redraws once when it starts to overflow, to name its
    // scroll region, and then stays drawn.
    let renders = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let renders = renders.clone();
        move || {
            renders.set(renders.get() + 1);
            div()
                .h(px(100.0))
                .child(
                    Layout::new()
                        .content(LayoutContent::new().child(div().h(px(400.0))))
                        .end(LayoutPanel::new().width(px(80.0)).label("Details")),
                )
                .into_any_element()
        }
    });
    wait(cx, 50);
    let settled = renders.get();
    wait(cx, 50);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        renders.get() <= settled + 1,
        "{} > {settled} + 1",
        renders.get()
    );
}

/// A resizable start panel holding a button, its handle (with a divider)
/// and the rest of a 300px window. The panel starts 100px wide.
/// Whether every resize handle offers assistive technology its two steps.
fn handles_step(cx: &mut VisualTestContext) -> bool {
    let tree = accessibility_tree(cx);
    let nodes = tree.as_object().unwrap().values();
    let handles: Vec<_> = nodes
        .filter(|node| node["aria"]["role"] == "Splitter")
        .map(|node| node["aria"]["on_action"].to_string())
        .collect();
    assert!(!handles.is_empty());
    handles
        .iter()
        .all(|actions| actions.contains("Increment") && actions.contains("Decrement"))
}

#[gpui::test]
fn a_column_resize_handle_steps_for_assistive_technology(cx: &mut TestAppContext) {
    let cx = mount(cx, || resize_table(&Rc::default(), &Rc::default()));
    assert!(handles_step(cx));
}

#[gpui::test]
fn a_resize_handle_steps_for_assistive_technology(cx: &mut TestAppContext) {
    let state = Rc::new(Cell::new(ResizableState::new(100.0)));
    let cx = mount_resizable(cx, &state, true);
    assert!(handles_step(cx));
}

fn mount_resizable<'a>(
    cx: &'a mut TestAppContext,
    state: &Rc<Cell<ResizableState>>,
    collapsible: bool,
) -> &'a mut VisualTestContext {
    let state = state.clone();
    mount_in_root(cx, move || {
        let kept = state.clone();
        let region = Resizable::new("side", state.get())
            .min_size(60.0)
            .max_size(200.0)
            .collapsible(collapsible)
            .on_change(move |next, window, _| {
                kept.set(*next);
                window.refresh();
            });
        div()
            .flex()
            .size_full()
            .child(
                LayoutPanel::new()
                    .resizable(&region)
                    .child(Button::new("inside", "Inside")),
            )
            .child(ResizeHandle::new(&region).has_divider(true))
            .child(div().flex_1())
            .into_any_element()
    })
}

#[gpui::test]
fn resize_handle_steps_with_keyboard_and_collapses(cx: &mut TestAppContext) {
    let state = Rc::new(Cell::new(ResizableState::new(100.0)));
    let cx = mount_resizable(cx, &state, true);
    let size = |state: &Rc<Cell<ResizableState>>| state.get().size;

    // The button inside the panel, then the handle.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "right");
    assert_eq!(size(&state), 110.0);
    press(cx, "shift-right");
    assert_eq!(size(&state), 160.0);
    press(cx, "left");
    assert_eq!(size(&state), 150.0);
    press(cx, "end");
    assert_eq!(size(&state), 200.0);
    press(cx, "home");
    assert_eq!(size(&state), 60.0);

    // Enter collapses and keeps the size; Enter again opens it.
    press(cx, "enter");
    assert_eq!(state.get(), ResizableState::new(60.0).collapsed(true));
    press(cx, "enter");
    assert_eq!(state.get(), ResizableState::new(60.0));

    // Below the collapsed size, a step down collapses; the growing arrow
    // opens it one step past the minimum.
    press(cx, "shift-left");
    assert!(state.get().collapsed);
    press(cx, "left");
    assert!(state.get().collapsed);
    press(cx, "right");
    assert_eq!(state.get(), ResizableState::new(70.0));
}

#[gpui::test]
fn a_collapsing_panel_slides_shut_and_open(cx: &mut TestAppContext) {
    let state = Rc::new(Cell::new(ResizableState::new(100.0)));
    let cx = mount_resizable(cx, &state, true);
    let handle = |cx: &mut VisualTestContext| {
        let splitter = |window: &mut Window| window.find_all_by_role(Role::Splitter);
        cx.update(|window, _| f32::from(splitter(window)[0].bounds().left()))
    };
    let inside = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            let button = window.try_find_by_label("Inside")?;
            Some(f32::from(button.bounds().left()))
        })
    };
    let at_rest = inside(cx);
    assert_eq!(handle(cx), 100.0);
    press(cx, "tab");
    press(cx, "tab");

    let later = |cx: &mut VisualTestContext, ms: u64| {
        wait(cx, ms);
        settle(cx);
    };

    press_settled(cx, "enter");
    later(cx, 60);
    let midway = handle(cx);
    assert!(midway > 0.0 && midway < 100.0, "{midway}");
    // Its content stays where it is behind the edge.
    assert_eq!(inside(cx), at_rest);
    later(cx, 1000);
    assert_eq!((handle(cx), inside(cx)), (0.0, None));

    press_settled(cx, "enter");
    later(cx, 60);
    let midway = handle(cx);
    assert!(midway > 0.0 && midway < 100.0, "{midway}");
    later(cx, 1000);
    assert_eq!((handle(cx), inside(cx)), (100.0, at_rest));

    cx.update(|_, cx| cx.set_reduce_motion(true));
    press(cx, "enter");
    settle(cx);
    assert_eq!(handle(cx), 0.0);
}

#[gpui::test]
fn a_side_nav_slides_to_its_rail_and_back(cx: &mut TestAppContext) {
    let collapsed = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let collapsed = collapsed.clone();
        move || {
            gpui_asterism::HStack::new()
                .w(px(600.0))
                .h(px(200.0))
                .child(
                    SideNav::new("nav")
                        .collapsible(true)
                        .collapsed(collapsed.get()),
                )
                .child(Button::new("beside", "Beside"))
                .into_any_element()
        }
    });
    let beside = |cx: &mut VisualTestContext| {
        cx.update(|window, _| f32::from(window.find_by_label("Beside").bounds().left()))
    };
    let turn = |cx: &mut VisualTestContext, to: bool| {
        collapsed.set(to);
        cx.update(|window, _| window.refresh());
        settle(cx);
        wait(cx, 60);
        settle(cx);
        let midway = beside(cx);
        wait(cx, 1000);
        settle(cx);
        (midway, beside(cx))
    };
    let open = beside(cx);
    let (midway, rail) = turn(cx, true);
    assert!(rail < midway && midway < open, "{rail} {midway} {open}");
    let (midway, back) = turn(cx, false);
    assert!(rail < midway && midway < open, "{rail} {midway} {open}");
    assert_eq!(back, open);
}

#[gpui::test]
fn a_side_nav_follows_its_dragged_edge_in_both_directions(cx: &mut TestAppContext) {
    let width = Rc::new(Cell::new(0.0));
    let cx = mount_in_root(cx, {
        let width = width.clone();
        move || {
            let width = width.clone();
            gpui_asterism::HStack::new()
                .w(px(600.0))
                .h(px(200.0))
                .child(
                    SideNav::new("nav")
                        .resizable(true)
                        .default_width(px(260.0))
                        .on_width_change(move |to, _, _| width.set(f32::from(*to))),
                )
                .into_any_element()
        }
    });
    let drag = |cx: &mut VisualTestContext, from: f32, to: f32| {
        let at = |x: f32| point(px(x), px(100.0));
        let (left, none) = (MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_down(at(from), left, none);
        // The first move starts the drag.
        cx.simulate_mouse_move(at(f32::midpoint(from, to)), left, none);
        cx.simulate_mouse_move(at(to), left, none);
        cx.simulate_mouse_up(at(to), left, none);
        settle(cx);
    };
    // Further than the edge follows in a frame, over the page beside it.
    drag(cx, 258.0, 358.0);
    assert_eq!(width.get(), 360.0);
    drag(cx, 358.0, 298.0);
    assert_eq!(width.get(), 300.0);

    cx.update(|window, cx| {
        gpui_asterism::base::LayoutDirection::Rtl.set_global(cx);
        window.refresh();
    });
    settle(cx);
    drag(cx, 302.0, 202.0);
    assert_eq!(width.get(), 400.0);
    drag(cx, 202.0, 252.0);
    assert_eq!(width.get(), 350.0);
}

#[gpui::test]
fn right_to_left_a_resize_handle_grows_its_pane_leftward(cx: &mut TestAppContext) {
    let state = Rc::new(Cell::new(ResizableState::new(100.0)));
    let cx = mount_resizable(cx, &state, true);
    cx.update(|_, cx| gpui_asterism::base::LayoutDirection::Rtl.set_global(cx));
    settle(cx);
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "left");
    assert_eq!(state.get().size, 110.0);
    press(cx, "right");
    press(cx, "right");
    assert_eq!(state.get().size, 90.0);
}

#[gpui::test]
fn resize_handle_ignores_keys_it_does_not_own(cx: &mut TestAppContext) {
    let state = Rc::new(Cell::new(ResizableState::new(100.0)));
    let cx = mount_resizable(cx, &state, false);
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "ctrl-right");
    press(cx, "enter");
    press(cx, "shift-left");
    press(cx, "shift-left");
    // Not collapsible: Enter does nothing and the pane stops at its minimum.
    assert_eq!(state.get(), ResizableState::new(60.0));
}

#[gpui::test]
fn resize_handle_drags_and_collapses_on_release(cx: &mut TestAppContext) {
    let state = Rc::new(Cell::new(ResizableState::new(100.0)));
    let cx = mount_resizable(cx, &state, true);
    let left = Some(MouseButton::Left);
    let draw = |cx: &mut VisualTestContext| cx.update(|window, cx| window.draw(cx).clear(cx));

    // Grabbed a few pixels off the line, inside the grab zone.
    cx.simulate_mouse_down(
        point(px(104.0), px(50.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    draw(cx);
    cx.simulate_mouse_move(point(px(144.0), px(50.0)), left, Modifiers::default());
    draw(cx);
    assert_eq!(state.get(), ResizableState::new(140.0));
    // Mid-drag, an open pane stops at its minimum instead of collapsing.
    cx.simulate_mouse_move(point(px(24.0), px(50.0)), left, Modifiers::default());
    draw(cx);
    assert_eq!(state.get(), ResizableState::new(60.0));
    // Released short of the collapsed size, it collapses and keeps the size
    // it had when the drag began.
    cx.simulate_mouse_up(
        point(px(24.0), px(50.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    draw(cx);
    assert_eq!(state.get(), ResizableState::new(100.0).collapsed(true));

    // Moving after the release changes nothing.
    cx.simulate_mouse_move(point(px(150.0), px(50.0)), None, Modifiers::default());
    draw(cx);
    assert!(state.get().collapsed);
}

#[gpui::test]
fn side_nav_resizes_by_keys_and_drag(cx: &mut TestAppContext) {
    let widths = Rc::new(RefCell::new(Vec::new()));
    let collapsed = Rc::new(Cell::new(false));
    let (seen, folded) = (widths.clone(), collapsed.clone());
    let cx = mount_in_root(cx, move || {
        let (seen, folded) = (seen.clone(), folded.clone());
        SideNav::new("nav")
            .collapsible(true)
            .resizable(true)
            .default_width(px(200.0))
            .on_width_change(move |width, _, _| seen.borrow_mut().push(f32::from(*width)))
            .on_collapsed_change(move |next, _, _| folded.set(*next))
            .into_any_element()
    });
    let left = Some(MouseButton::Left);
    let draw = |cx: &mut VisualTestContext| cx.update(|window, cx| window.draw(cx).clear(cx));

    // The collapse button, then the handle.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "right");
    press(cx, "home");
    assert_eq!(*widths.borrow(), [210.0, 180.0]);

    let drag = |cx: &mut VisualTestContext, from: f32, to: f32| {
        cx.simulate_mouse_down(
            point(px(from), px(50.0)),
            MouseButton::Left,
            Modifiers::default(),
        );
        draw(cx);
        cx.simulate_mouse_move(point(px(to), px(50.0)), left, Modifiers::default());
        draw(cx);
    };
    drag(cx, 172.0, 202.0);
    assert_eq!(widths.borrow().last(), Some(&210.0));
    // Under the threshold it stops at its minimum, and collapses once let
    // go, keeping the width the drag began with.
    cx.simulate_mouse_move(point(px(100.0), px(50.0)), left, Modifiers::default());
    draw(cx);
    assert_eq!(widths.borrow().last(), Some(&180.0));
    assert!(!collapsed.get());
    cx.simulate_mouse_up(
        point(px(100.0), px(50.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert!(collapsed.get());
}

#[gpui::test]
fn resize_handle_toggles_on_double_click(cx: &mut TestAppContext) {
    let state = Rc::new(Cell::new(ResizableState::new(100.0)));
    let cx = mount_resizable(cx, &state, true);
    cx.simulate_click(point(px(100.0), px(50.0)), Modifiers::default());
    cx.simulate_event(gpui_asterism::MouseDownEvent {
        button: MouseButton::Left,
        position: point(px(100.0), px(50.0)),
        modifiers: Modifiers::default(),
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_mouse_up(
        point(px(100.0), px(50.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(state.get(), ResizableState::new(100.0).collapsed(true));
}

#[gpui::test]
fn a_collapsing_panel_hands_focus_to_its_handle(cx: &mut TestAppContext) {
    let state = Rc::new(Cell::new(ResizableState::new(100.0)));
    let cx = mount_resizable(cx, &state, true);
    // Focus on the button inside the panel, then the app collapses it.
    press(cx, "tab");
    state.set(ResizableState::new(100.0).collapsed(true));
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // The handle has focus: Enter opens the panel again.
    press(cx, "enter");
    assert_eq!(state.get(), ResizableState::new(100.0));
}

/// A pagination across the 300px harness whose page lives in `page`; each
/// page asked for is pushed to `reported`.
fn pagination(
    page: &Rc<Cell<usize>>,
    reported: &Rc<RefCell<Vec<usize>>>,
    configure: impl Fn(Pagination) -> Pagination + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (page, reported) = (page.clone(), reported.clone());
    move || {
        let (store, reported) = (page.clone(), reported.clone());
        configure(
            Pagination::new("pages", page.get()).on_change(move |next, _, _| {
                reported.borrow_mut().push(*next);
                store.set(*next);
            }),
        )
        .into_any_element()
    }
}

// With five pages of md buttons 32px tall and 4px apart: previous, the
// pages (each about 31px wide), then next.
const PAGE_Y: f32 = 16.0;
const PREVIOUS_X: f32 = 16.0;
fn page_x(n: usize) -> f32 {
    36.0 + (n - 1) as f32 * 35.0 + 15.0
}
const NEXT_X: f32 = 227.0;

#[gpui::test]
fn pagination_pages_go_to_the_page_clicked(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(1));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, pagination(&page, &reported, |p| p.total_pages(5)));

    // Previous is disabled on the first page.
    click(cx, PREVIOUS_X, PAGE_Y);
    assert!(reported.borrow().is_empty());
    click(cx, page_x(3), PAGE_Y);
    assert_eq!(*reported.borrow(), [3]);
    click(cx, NEXT_X, PAGE_Y);
    click(cx, NEXT_X, PAGE_Y);
    assert_eq!(*reported.borrow(), [3, 4, 5]);
    // Next is disabled on the last page; previous goes back.
    click(cx, NEXT_X, PAGE_Y);
    click(cx, PREVIOUS_X, PAGE_Y);
    assert_eq!(*reported.borrow(), [3, 4, 5, 4]);
}

#[gpui::test]
fn pagination_steps_stop_at_the_ends(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(2));
    let reported = Rc::new(RefCell::new(Vec::new()));
    // Only previous and next, side by side.
    let cx = mount(
        cx,
        pagination(&page, &reported, |p| {
            p.total_pages(9).step(4).variant(PaginationVariant::None)
        }),
    );
    click(cx, 52.0, PAGE_Y);
    click(cx, 52.0, PAGE_Y);
    assert_eq!(*reported.borrow(), [6, 9], "the second step stops at 9");
    click(cx, PREVIOUS_X, PAGE_Y);
    click(cx, PREVIOUS_X, PAGE_Y);
    assert_eq!(*reported.borrow(), [6, 9, 5, 1], "and back at 1");
}

#[gpui::test]
fn a_disabled_pagination_reports_nothing(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(2));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        pagination(&page, &reported, |p| p.total_pages(5).disabled(true)),
    );
    click(cx, PREVIOUS_X, PAGE_Y);
    click(cx, page_x(4), PAGE_Y);
    click(cx, NEXT_X, PAGE_Y);
    assert!(reported.borrow().is_empty());
}

#[gpui::test]
fn pagination_dots_follow_the_arrow_keys(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(2));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(
        cx,
        pagination(&page, &reported, |p| {
            p.total_pages(4).variant(PaginationVariant::Dots)
        }),
    );
    activate(cx);
    // Previous is the first stop on page 2; the dots are one stop after it,
    // entered on the current page.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "right");
    assert_eq!(*reported.borrow(), [3]);
    press(cx, "right");
    press(cx, "right");
    assert_eq!(*reported.borrow(), [3, 4, 1], "wraps past the last dot");
    press(cx, "left");
    assert_eq!(*reported.borrow(), [3, 4, 1, 4]);
    press(cx, "home");
    press(cx, "down");
    press(cx, "end");
    assert_eq!(*reported.borrow(), [3, 4, 1, 4, 1, 4]);
}

#[gpui::test]
fn pagination_comes_back_from_a_page_past_the_end(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(10));
    let reported = Rc::new(RefCell::new(Vec::new()));
    // The page count wins over the items'.
    let cx = mount(
        cx,
        pagination(&page, &reported, |p| {
            p.total_pages(5)
                .total_items(1000)
                .variant(PaginationVariant::None)
        }),
    );
    click(cx, PREVIOUS_X, PAGE_Y);
    click(cx, 52.0, PAGE_Y);
    assert_eq!(*reported.borrow(), [5], "and there is no next page");
}

#[gpui::test]
fn the_pagination_page_box_goes_to_the_page_typed(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(1));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(
        cx,
        pagination(&page, &reported, |p| {
            p.total_pages(12).variant(PaginationVariant::Input)
        }),
    );
    activate(cx);
    // First and previous are disabled on page 1: Tab lands in the box.
    press(cx, "tab");
    press(cx, "end");
    press(cx, "backspace");
    cx.simulate_input("7");
    draw(cx);
    assert!(reported.borrow().is_empty(), "typing only drafts");
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [7]);
    // Past the last page, the entry lands on it.
    press(cx, "end");
    press(cx, "backspace");
    cx.simulate_input("40");
    draw(cx);
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [7, 12]);
}

#[gpui::test]
fn choosing_a_page_size_goes_back_to_page_one(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(3));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let sizes = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let sizes = sizes.clone();
        pagination(&page, &reported, move |p| {
            let sizes = sizes.clone();
            p.total_items(240)
                .page_size(10)
                .page_size_options([10, 25, 50])
                .variant(PaginationVariant::None)
                .on_page_size_change(move |size, _, _| sizes.borrow_mut().push(*size))
        })
    });
    activate(cx);
    // The selector comes first; typeahead on its closed trigger picks.
    press(cx, "tab");
    press_settled(cx, "5");
    assert_eq!(*sizes.borrow(), [50]);
    assert_eq!(*reported.borrow(), [1]);
}

#[gpui::test]
fn pagination_with_no_items_draws_no_controls(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(2));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, pagination(&page, &reported, |p| p.total_items(0)));
    // Where previous would be.
    click(cx, PREVIOUS_X, PAGE_Y);
    assert!(reported.borrow().is_empty());
}

const PEOPLE: [&str; 5] = ["Ada", "Alan", "Grace", "Edsger", "Barbara"];

/// A table of [`PEOPLE`], `per_page` a page, with its pagination at
/// `position`, then a button that counts its presses in `after`.
fn paged_table(
    page: &Rc<Cell<usize>>,
    reported: &Rc<RefCell<Vec<usize>>>,
    after: &Rc<Cell<usize>>,
    per_page: usize,
    position: TablePaginationPosition,
) -> impl Fn() -> AnyElement + 'static {
    let (page, reported, after) = (page.clone(), reported.clone(), after.clone());
    move || {
        let (store, reported, after) = (page.clone(), reported.clone(), after.clone());
        div()
            .w(px(300.0))
            .child(
                Table::new("people")
                    .columns([TableColumn::new("name", "Name")])
                    .rows(
                        paginate(&PEOPLE, page.get(), per_page)
                            .iter()
                            .map(|name| TableRow::new(*name).cell(*name)),
                    )
                    .pagination(
                        TablePagination::new(page.get())
                            .total_items(PEOPLE.len())
                            .page_size(per_page)
                            .position(position)
                            .on_change(move |next, window, _| {
                                reported.borrow_mut().push(*next);
                                store.set(*next);
                                window.refresh();
                            }),
                    ),
            )
            .child(
                Button::new("after", "After").on_click(move |_, _, _| after.set(after.get() + 1)),
            )
            .into_any_element()
    }
}

#[gpui::test]
fn table_pagination_moves_through_the_pages(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(1));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let after = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        paged_table(&page, &reported, &after, 2, TablePaginationPosition::Below),
    );
    // Previous is disabled on page 1: the pages 1 to 3, then next.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [3]);
    assert_eq!(paginate(&PEOPLE, page.get(), 2), ["Barbara"]);
    // Next is disabled on the last page, so Tab leaves the controls.
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(after.get(), 1);
    assert_eq!(*reported.borrow(), [3]);
}

#[gpui::test]
fn table_pagination_draws_on_both_sides(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(1));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let after = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        paged_table(&page, &reported, &after, 2, TablePaginationPosition::Both),
    );
    // Above: pages 1 to 3 and next; then the same below.
    for _ in 0..4 {
        press(cx, "tab");
    }
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [2]);
    // Page 2 enables previous on both sides: 5 stops each. Focus stays on
    // the upper next; four more stops reach the lower page 3.
    for _ in 0..4 {
        press(cx, "tab");
    }
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [2, 3]);
    assert_eq!(after.get(), 0);
}

#[gpui::test]
fn table_pagination_hides_on_a_single_page(cx: &mut TestAppContext) {
    let page = Rc::new(Cell::new(1));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let after = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        paged_table(&page, &reported, &after, 5, TablePaginationPosition::Below),
    );
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(after.get(), 1);
    assert!(reported.borrow().is_empty());
}

type FilterReports = Rc<RefCell<Vec<(SharedString, Option<TableFilterValue>)>>>;

/// A table of orders whose one column filters with `filter`, placed by
/// `variant`, reporting each change into `reported` and keeping it.
fn filtered_table(
    filter: TableFilter,
    variant: TableFilterVariant,
    reported: &FilterReports,
) -> impl Fn() -> AnyElement + 'static {
    let values = Rc::new(RefCell::new(Vec::<(SharedString, TableFilterValue)>::new()));
    let reported = reported.clone();
    move || {
        let (values_out, reported) = (values.clone(), reported.clone());
        div()
            .w(px(300.0))
            .child(
                Table::new("orders")
                    .filter_variant(variant)
                    .filters(values.borrow().clone())
                    .on_filter_change(move |(key, next), window, _| {
                        reported.borrow_mut().push((key.clone(), next.clone()));
                        let mut values = values_out.borrow_mut();
                        values.retain(|(k, _)| k != key);
                        if let Some(next) = next {
                            values.push((key.clone(), next.clone()));
                        }
                        window.refresh();
                    })
                    .columns([TableColumn::new("name", "Customer").filter(filter.clone())])
                    .rows([TableRow::new("ada").cell("Ada Lovelace")]),
            )
            .into_any_element()
    }
}

#[gpui::test]
fn table_popover_filter_drafts_until_apply(cx: &mut TestAppContext) {
    let reported = FilterReports::default();
    let cx = mount_in_root(
        cx,
        filtered_table(TableFilter::text(), TableFilterVariant::Popover, &reported),
    );
    activate(cx);
    // The funnel opens the popover, and focus enters its field.
    press(cx, "tab");
    press(cx, "enter");
    cx.run_until_parked();
    draw(cx);
    cx.simulate_input("Ada");
    draw(cx);
    assert!(reported.borrow().is_empty(), "the popover only drafts");
    // Reset, then Apply.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(
        *reported.borrow(),
        [("name".into(), Some(TableFilterValue::from("Ada")))]
    );

    // Reopened, Reset clears the filter.
    press(cx, "tab");
    press(cx, "enter");
    cx.run_until_parked();
    draw(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(reported.borrow().last(), Some(&("name".into(), None)));
}

#[gpui::test]
fn table_inline_number_filter_applies_as_it_is_typed(cx: &mut TestAppContext) {
    let reported = FilterReports::default();
    let cx = mount_in_root(
        cx,
        filtered_table(
            TableFilter::integer().min(0.0),
            TableFilterVariant::Inline,
            &reported,
        ),
    );
    activate(cx);
    press(cx, "tab");
    cx.simulate_input("12");
    draw(cx);
    assert_eq!(
        reported.borrow().last(),
        Some(&("name".into(), Some(TableFilterValue::Number(12.0))))
    );
    // An empty draft is no number yet; it clears the filter on commit.
    press(cx, "backspace");
    press(cx, "backspace");
    assert_eq!(
        reported.borrow().last(),
        Some(&("name".into(), Some(TableFilterValue::Number(1.0))))
    );
    press(cx, "enter");
    assert_eq!(reported.borrow().last(), Some(&("name".into(), None)));
}

#[gpui::test]
fn table_multi_choice_filter_reports_every_choice(cx: &mut TestAppContext) {
    let reported = FilterReports::default();
    let choices = |values: &[&'static str]| {
        let values = values.iter().map(|v| SharedString::from(*v)).collect();
        Some(TableFilterValue::Choices(values))
    };
    let cx = mount_in_root(
        cx,
        filtered_table(
            TableFilter::choices([("paid", "Paid"), ("late", "Late")]),
            TableFilterVariant::Inline,
            &reported,
        ),
    );
    activate(cx);
    press(cx, "tab");
    // Select all is the first row, then Paid and Late.
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(
        *reported.borrow(),
        [
            ("name".into(), choices(&["paid"])),
            ("name".into(), choices(&["paid", "late"])),
        ]
    );
    // With nothing selected, the column is unfiltered.
    press_settled(cx, "home");
    press_settled(cx, "enter");
    assert_eq!(reported.borrow().last(), Some(&("name".into(), None)));
}

/// The bordered boxes, top to bottom, as (x, y, width, height) in logical
/// pixels: the fields' frames.
fn field_frames(cx: &mut VisualTestContext) -> Vec<(f32, f32, f32, f32)> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let mut frames: Vec<_> = window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.border_widths.top.0 > 0.0)
            .map(|q| {
                let b = q.bounds;
                (
                    b.origin.x.0 / scale,
                    b.origin.y.0 / scale,
                    b.size.width.0 / scale,
                    b.size.height.0 / scale,
                )
            })
            .collect();
        frames.sort_by(|a, b| a.1.total_cmp(&b.1));
        // A border paints as several tiles over the same box.
        frames.dedup();
        frames
    })
}

/// Drag a text area's grip, inside its frame's bottom-right corner, by `dy`.
fn drag_grip(cx: &mut VisualTestContext, (x, y, w, h): (f32, f32, f32, f32), dy: f32) {
    let left = MouseButton::Left;
    let start = point(px(x + w - 6.0), px(y + h - 6.0));
    cx.simulate_mouse_down(start, left, Modifiers::default());
    cx.simulate_mouse_move(
        start + point(px(0.0), px(dy / 2.0)),
        left,
        Modifiers::default(),
    );
    cx.simulate_mouse_move(start + point(px(0.0), px(dy)), left, Modifiers::default());
    cx.simulate_mouse_up(start + point(px(0.0), px(dy)), left, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn text_area_grip_drags_only_its_own_height_down_to_one_row(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .flex()
            .flex_col()
            .child(TextArea::new("notes", "Notes").rows(2))
            .child(TextArea::new("bio", "Bio").rows(2))
            .into_any_element()
    });
    let before = field_frames(cx);
    assert_eq!(before.len(), 2, "{before:?}");
    let line = cx.update(|_, cx| cx.tokens().text.body.line_height());

    drag_grip(cx, before[1], 30.0);
    let taller = field_frames(cx);
    assert!(
        (taller[1].3 - (before[1].3 + 30.0)).abs() < 0.5,
        "{taller:?} from {before:?}"
    );
    assert_eq!(taller[0], before[0], "the other field keeps its height");

    // Dragged far up, the field keeps a single row.
    drag_grip(cx, taller[1], -200.0);
    let shortest = field_frames(cx);
    assert!(
        (shortest[1].3 - (before[1].3 - line)).abs() < 0.5,
        "{shortest:?}: one row less than two rows ({before:?})"
    );
    // The height survives a re-render.
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(field_frames(cx), shortest);
}

/// A field's label tooltip is a Tab stop before its control, with a
/// visible label or a hidden one, and leaving it for the control closes it.
#[gpui::test]
fn label_tooltip_comes_before_the_control(cx: &mut TestAppContext) {
    for hidden in [false, true] {
        let value = Rc::new(RefCell::new(SharedString::default()));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let input = text_input(&value, &reported, true, move |input| {
            input
                .label_hidden(hidden)
                .label_tooltip("Shown to editors only")
        });
        let cx = mount_in_root(cx, input);
        activate(cx);
        press(cx, "tab");
        assert!(
            settled_tooltip(cx).is_some(),
            "hidden {hidden}: the first Tab reaches the info tip"
        );
        press(cx, "enter");
        assert!(
            settled_tooltip(cx).is_some(),
            "hidden {hidden}: Enter pins it"
        );

        press(cx, "tab");
        wait(cx, 200);
        assert!(
            settled_tooltip(cx).is_none(),
            "hidden {hidden}: moving on to the control closes it"
        );
        cx.simulate_input("a");
        assert_eq!(
            *reported.borrow(),
            ["a"],
            "hidden {hidden}: the control has focus"
        );
    }
}

/// Lets a popup that opened or closed show its content or go away.
fn settle_layers(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        settle(cx);
        wait(cx, 300);
    }
    settle(cx);
}

/// How many lists and dialogs are open.
fn open_layers(cx: &mut VisualTestContext) -> usize {
    ["ListBox", "Dialog"]
        .iter()
        .map(|role| nodes_with_role(cx, role).len())
        .sum()
}

/// Where a field's label and the description under it are, at the window's
/// top-left corner.
const LABEL_AND_DESCRIPTION: [(f32, f32); 2] = [(10.0, 10.0), (10.0, 30.0)];

#[gpui::test]
fn pressing_a_label_or_description_focuses_the_text_field(cx: &mut TestAppContext) {
    let fields: [fn() -> AnyElement; 5] = [
        || {
            TextArea::new("notes", "Notes")
                .description("Help")
                .into_any_element()
        },
        || {
            NumberInput::new("seats", "Seats")
                .description("Help")
                .into_any_element()
        },
        || {
            TimeInput::new("at", "At")
                .description("Help")
                .into_any_element()
        },
        || {
            let people = [SearchableItem::new("ada", "Ada")];
            Typeahead::new("lead", "Lead", people)
                .description("Help")
                .into_any_element()
        },
        || {
            let people = [SearchableItem::new("ada", "Ada")];
            Tokenizer::new("team", "Team", people)
                .description("Help")
                .into_any_element()
        },
    ];
    for (index, field) in fields.into_iter().enumerate() {
        for (x, y) in LABEL_AND_DESCRIPTION {
            let cx = mount_in_root(cx, field);
            activate(cx);
            click(cx, x, y);
            assert!(
                cx.update(|window, cx| window.focused(cx).is_some()),
                "field {index} at {y}"
            );
        }
    }

    for (x, y) in LABEL_AND_DESCRIPTION {
        let value = Rc::new(RefCell::new(SharedString::default()));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let input = text_input(&value, &reported, true, |input| input.description("Help"));
        let cx = mount_in_root(cx, input);
        activate(cx);
        click(cx, x, y);
        cx.simulate_input("a");
        assert_eq!(*reported.borrow(), ["a"], "at {y}");
    }
}

#[gpui::test]
fn pressing_a_label_opens_what_its_control_opens(cx: &mut TestAppContext) {
    let fields: [(&str, fn() -> AnyElement); 6] = [
        ("selector", || {
            Selector::new("fruit", "Fruit")
                .options(["Apple", "Pear"])
                .description("Help")
                .into_any_element()
        }),
        ("multi selector", || {
            MultiSelector::new("teams", "Teams")
                .options(["Web", "Sales"])
                .description("Help")
                .into_any_element()
        }),
        ("complex selector", || {
            gpui_asterism::ComplexSelector::new("berth", "Berth")
                .content(|_, _, _| Button::new("take", "Take").into_any_element())
                .description("Help")
                .into_any_element()
        }),
        ("date", || {
            DateInput::new("due", "Due")
                .description("Help")
                .into_any_element()
        }),
        ("date range", || {
            DateRangeInput::new("stay", "Stay")
                .description("Help")
                .into_any_element()
        }),
        ("date and time", || {
            DateTimeInput::new("start", "Start")
                .description("Help")
                .into_any_element()
        }),
    ];
    for (name, field) in fields {
        for (x, y) in LABEL_AND_DESCRIPTION {
            let cx = mount_in_root(cx, field);
            activate(cx);
            assert_eq!(open_layers(cx), 0, "{name}");
            click(cx, x, y);
            settle_layers(cx);
            assert_ne!(open_layers(cx), 0, "{name}: a press at {y} opens it");
            click(cx, x, y);
            settle_layers(cx);
            assert_eq!(open_layers(cx), 0, "{name}: another at {y} closes it");
            assert!(
                cx.update(|window, cx| window.focused(cx).is_some()),
                "{name}: it keeps the focus"
            );
            click(cx, x, y);
            settle_layers(cx);
            assert_ne!(open_layers(cx), 0, "{name}: a third at {y} opens it");
        }
    }
}

#[gpui::test]
fn pressing_a_file_inputs_label_opens_the_dialog(cx: &mut TestAppContext) {
    let cx = mount(cx, || FileInput::new("cv", "Resume").into_any_element());
    click(cx, 10.0, 10.0);
    assert!(cx.did_prompt_for_paths());
}

#[gpui::test]
fn pressing_the_label_of_a_disabled_field_or_a_group_does_nothing(cx: &mut TestAppContext) {
    let fields: [(&str, fn() -> AnyElement); 4] = [
        ("disabled input", || {
            TextInput::new("name", "Name")
                .disabled(true)
                .description("Help")
                .into_any_element()
        }),
        ("disabled selector", || {
            Selector::new("fruit", "Fruit")
                .options(["Apple", "Pear"])
                .disabled(true)
                .description("Help")
                .into_any_element()
        }),
        ("slider", || {
            Slider::new("volume", "Volume")
                .value(20.0)
                .description("Help")
                .into_any_element()
        }),
        ("group", || {
            InputGroup::new("price", "Price")
                .child(TextInput::new("amount", "Amount"))
                .description("Help")
                .into_any_element()
        }),
    ];
    for (name, field) in fields {
        for (x, y) in LABEL_AND_DESCRIPTION {
            let cx = mount_in_root(cx, field);
            activate(cx);
            click(cx, x, y);
            settle_layers(cx);
            assert_eq!(open_layers(cx), 0, "{name}");
            assert!(
                cx.update(|window, cx| window.focused(cx).is_none()),
                "{name} at {y}"
            );
        }
    }
}

/// The tooltip's surface once its entrance has played: it fades in from
/// nothing, which paints no quad.
fn settled_tooltip(cx: &mut VisualTestContext) -> Option<(f32, f32)> {
    wait(cx, 300);
    tooltip_surface(cx)
}

fn info_tip() -> AnyElement {
    InfoTip::new("help", "Editors can change this field")
        .label("About editing")
        .into_any_element()
}

#[gpui::test]
fn info_tip_previews_on_hover_and_a_click_pins_it(cx: &mut TestAppContext) {
    let cx = mount(cx, info_tip);
    hover(cx, 10.0, 10.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "hover previews the help");

    click(cx, 10.0, 10.0);
    hover(cx, 250.0, 250.0);
    wait(cx, 500);
    assert!(
        tooltip_surface(cx).is_some(),
        "a click pins it: it stays after the pointer leaves"
    );

    hover(cx, 10.0, 10.0);
    click(cx, 10.0, 10.0);
    assert!(tooltip_surface(cx).is_none(), "a second press closes it");
    wait(cx, 500);
    assert!(
        tooltip_surface(cx).is_none(),
        "and the resting pointer does not bring the preview back"
    );
}

#[gpui::test]
fn info_tip_pins_from_a_click_without_a_preview(cx: &mut TestAppContext) {
    let cx = mount(cx, info_tip);
    click(cx, 10.0, 10.0);
    hover(cx, 250.0, 250.0);
    wait(cx, 300);
    assert!(tooltip_surface(cx).is_some(), "the click alone pins it");

    click(cx, 250.0, 250.0);
    assert!(tooltip_surface(cx).is_none(), "a press outside closes it");
}

#[gpui::test]
fn info_tip_pins_from_the_keyboard_and_escape_stops_at_it(cx: &mut TestAppContext) {
    let escapes = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let escapes = escapes.clone();
        move || {
            let escapes = escapes.clone();
            div()
                .on_key_down(move |event, _, _| {
                    if event.keystroke.key == "escape" {
                        escapes.set(escapes.get() + 1);
                    }
                })
                .child(info_tip())
                .into_any_element()
        }
    });
    activate(cx);
    press(cx, "tab");
    assert!(settled_tooltip(cx).is_some(), "keyboard focus previews it");

    press(cx, "enter");
    assert!(settled_tooltip(cx).is_some(), "Enter pins it");
    press(cx, "escape");
    assert!(
        settled_tooltip(cx).is_none(),
        "Escape closes the pinned help"
    );
    assert_eq!(escapes.get(), 0, "and goes no further");

    press(cx, "space");
    assert!(settled_tooltip(cx).is_some(), "Space pins it again");
    press(cx, "space");
    assert!(
        settled_tooltip(cx).is_none(),
        "a second press closes it, preview included"
    );
}

#[gpui::test]
fn info_tip_closes_when_focus_leaves(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .flex()
            .gap(px(40.0))
            .child(info_tip())
            .child(Button::new("next", "Next"))
            .into_any_element()
    });
    activate(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert!(settled_tooltip(cx).is_some());
    press(cx, "tab");
    wait(cx, 200);
    assert!(settled_tooltip(cx).is_none(), "Tab away ends the pin");
}

#[gpui::test]
fn info_tip_click_does_not_reach_a_clickable_parent(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            div()
                .id("row")
                .size_full()
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .child(info_tip())
                .into_any_element()
        }
    });
    click(cx, 10.0, 10.0);
    assert_eq!(clicks.get(), 0, "the press stops at the button");
    click(cx, 200.0, 200.0);
    assert_eq!(clicks.get(), 1);
}

fn stepper(
    active: &Rc<Cell<usize>>,
    reported: &Rc<RefCell<Vec<usize>>>,
    configure: impl Fn(Stepper) -> Stepper + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (active, reported) = (active.clone(), reported.clone());
    move || {
        let (store, reported) = (active.clone(), reported.clone());
        configure(
            Stepper::new("steps", active.get())
                .step(Step::new("Account"))
                .step(Step::new("Profile").disabled(true))
                .step(Step::new("Payment"))
                .on_step_click(move |step, _, _| {
                    reported.borrow_mut().push(*step);
                    store.set(*step);
                }),
        )
        .into_any_element()
    }
}

#[gpui::test]
fn stepper_steps_report_the_step_clicked(cx: &mut TestAppContext) {
    let active = Rc::new(Cell::new(0));
    let reported = Rc::new(RefCell::new(Vec::new()));
    // Three 100px steps, wide enough not to collapse.
    let cx = mount(
        cx,
        stepper(&active, &reported, |s| s.minimum_step_width(80.0)),
    );
    click(cx, 250.0, 14.0);
    assert_eq!(*reported.borrow(), [2]);
    // A disabled step stays inert.
    click(cx, 150.0, 14.0);
    assert_eq!(*reported.borrow(), [2]);
    click(cx, 50.0, 14.0);
    assert_eq!(*reported.borrow(), [2, 0]);
}

#[gpui::test]
fn stepper_steps_activate_from_the_keyboard(cx: &mut TestAppContext) {
    let active = Rc::new(Cell::new(0));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(
        cx,
        stepper(&active, &reported, |s| s.minimum_step_width(80.0)),
    );
    activate(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [0]);
    // The disabled step keeps its tab stop, as an `aria-disabled` button
    // does, but Enter does nothing there.
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [0]);
    press(cx, "tab");
    press(cx, "space");
    assert_eq!(*reported.borrow(), [0, 2]);
}

#[gpui::test]
fn a_collapsed_stepper_steps_past_disabled_steps(cx: &mut TestAppContext) {
    let active = Rc::new(Cell::new(0));
    let reported = Rc::new(RefCell::new(Vec::new()));
    // Three steps in 300px collapse under the default 112px a step; the
    // summary under the track has previous and next buttons.
    let cx = mount(cx, stepper(&active, &reported, |s| s));
    settle(cx);
    // Nothing comes before the first step.
    click(cx, 16.0, 25.0);
    assert!(reported.borrow().is_empty());
    click(cx, 284.0, 25.0);
    assert_eq!(*reported.borrow(), [2], "next skips the disabled step");
    settle(cx);
    click(cx, 16.0, 25.0);
    assert_eq!(*reported.borrow(), [2, 0], "and so does previous");
}

/// Balanced rows are 38px apart: `src` (`components` (`button.rs`,
/// `list.rs`), `lib.rs`), `tests` (`ui.rs`), `README.md`.
fn files() -> TreeList {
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

/// The labels of the tree's shown rows.
fn tree_rows(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| {
        window
            .find_all_by_role(Role::TreeItem)
            .iter()
            .map(|row| row.label().unwrap().to_string())
            .collect()
    })
}

/// The label of the tree row with focus.
fn tree_focus(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, _| {
        window
            .find_all_by_role(Role::TreeItem)
            .iter()
            .find(|row| row.focused() == Some(true))
            .map(|row| row.label().unwrap().to_string())
    })
}

/// A tree with keyboard focus on its tab stop.
fn mount_tree(
    cx: &mut TestAppContext,
    build: impl Fn() -> TreeList + 'static,
) -> &mut VisualTestContext {
    let cx = mount_in_root(cx, move || build().into_any_element());
    activate(cx);
    press(cx, "tab");
    settle(cx);
    cx
}

#[gpui::test]
fn tree_rows_toggle_by_pointer(cx: &mut TestAppContext) {
    let cx = mount(cx, || files().into_any_element());
    let all = [
        "src",
        "components",
        "button.rs",
        "list.rs",
        "lib.rs",
        "tests",
        "README.md",
    ];
    assert_eq!(tree_rows(cx), all);
    // Anywhere on a row with children, its chevron included, toggles once.
    click(cx, 200.0, 57.0);
    settle(cx);
    let collapsed = ["src", "components", "lib.rs", "tests", "README.md"];
    assert_eq!(tree_rows(cx), collapsed);
    click(cx, 32.0, 57.0);
    settle(cx);
    assert_eq!(tree_rows(cx), all);
    // A plain row does nothing.
    click(cx, 200.0, 95.0);
    settle(cx);
    assert_eq!(tree_rows(cx), all);
}

#[gpui::test]
fn a_tree_row_action_leaves_expanding_to_its_chevron(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let nested = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let (clicks, nested) = (clicks.clone(), nested.clone());
        move || {
            let count = |cell: &Rc<Cell<i32>>| {
                let cell = cell.clone();
                move |_: &gpui_asterism::ClickEvent, _: &mut Window, _: &mut gpui_asterism::App| {
                    cell.set(cell.get() + 1);
                }
            };
            TreeList::new("nav")
                .items([
                    TreeListItem::new("api", "API")
                        .on_click(count(&clicks))
                        .end_content(
                            Button::new("add", "Add")
                                .size(ElementSize::Sm)
                                .on_click(count(&nested)),
                        )
                        .item(TreeListItem::new("hooks", "Hooks")),
                    TreeListItem::new("old", "Old")
                        .disabled(true)
                        .on_click(count(&clicks))
                        .end_content(
                            Button::new("drop", "Drop")
                                .size(ElementSize::Sm)
                                .on_click(count(&nested)),
                        )
                        .item(TreeListItem::new("legacy", "Legacy")),
                ])
                .into_any_element()
        }
    });
    click(cx, 120.0, 20.0);
    assert_eq!((clicks.get(), nested.get()), (1, 0));
    assert_eq!(tree_rows(cx), ["API", "Old"]);
    // A control in the row keeps its click.
    let add = cx.update(|window, _| window.find_by_label("Add").bounds().center());
    click(cx, f32::from(add.x), f32::from(add.y));
    assert_eq!((clicks.get(), nested.get()), (1, 1));
    // The chevron only expands.
    click(cx, 16.0, f32::from(add.y));
    settle(cx);
    assert_eq!((clicks.get(), nested.get()), (1, 1));
    assert_eq!(tree_rows(cx), ["API", "Hooks", "Old"]);
    // A disabled row takes no click, nor does anything in it.
    let drop = cx.update(|window, _| window.find_by_label("Drop").bounds().center());
    for x in [16.0, 120.0, f32::from(drop.x)] {
        click(cx, x, f32::from(drop.y));
    }
    settle(cx);
    assert_eq!((clicks.get(), nested.get()), (1, 1));
    assert_eq!(tree_rows(cx), ["API", "Hooks", "Old"]);
}

#[gpui::test]
fn tree_keys_move_between_rows_and_toggle_them(cx: &mut TestAppContext) {
    let cx = mount_tree(cx, files);
    assert_eq!(tree_focus(cx).as_deref(), Some("src"));
    let mut go = |key: &str, row: &str| {
        press_settled(cx, key);
        assert_eq!(tree_focus(cx).as_deref(), Some(row), "after {key}");
    };
    // The ends do not wrap.
    go("up", "src");
    go("end", "README.md");
    go("down", "README.md");
    go("home", "src");
    // Right moves into an expanded row; a leaf has nowhere to go.
    go("right", "components");
    go("right", "button.rs");
    go("right", "button.rs");
    // Left moves out to the parent, then collapses it, then moves out.
    go("left", "components");
    go("left", "components");
    go("down", "lib.rs");
    go("up", "components");
    go("left", "src");
    // Right on a collapsed row expands it.
    go("right", "components");
    go("right", "components");
    go("down", "button.rs");
    // Enter and Space toggle a row without an action.
    go("up", "components");
    go("enter", "components");
    go("down", "lib.rs");
    go("up", "components");
    go("space", "components");
    go("down", "button.rs");
    // Letters move to the next row starting with them.
    go("l", "list.rs");
    go("l", "lib.rs");
    go("t", "lib.rs");
}

#[gpui::test]
fn right_to_left_tree_keys_go_in_with_left_and_out_with_right(cx: &mut TestAppContext) {
    let cx = mount_tree(cx, files);
    cx.update(|window, cx| {
        gpui_asterism::base::LayoutDirection::Rtl.set_global(cx);
        window.refresh();
    });
    settle(cx);
    let mut go = |key: &str, row: &str| {
        press_settled(cx, key);
        assert_eq!(tree_focus(cx).as_deref(), Some(row), "after {key}");
    };
    go("home", "src");
    go("left", "components");
    go("left", "button.rs");
    go("right", "components");
    // It collapses there, then moves out.
    go("right", "components");
    go("down", "lib.rs");
    go("up", "components");
    go("right", "src");
}

#[gpui::test]
fn tree_keys_run_row_actions_and_skip_disabled_rows(cx: &mut TestAppContext) {
    let clicked = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_tree(cx, {
        let clicked = clicked.clone();
        move || {
            let log = |name: &'static str| {
                let clicked = clicked.clone();
                move |_: &gpui_asterism::ClickEvent, _: &mut Window, _: &mut gpui_asterism::App| {
                    clicked.borrow_mut().push(name);
                }
            };
            TreeList::new("nav").items([
                TreeListItem::new("one", "One").on_click(log("one")),
                TreeListItem::new("off", "Off")
                    .disabled(true)
                    .on_click(log("off")),
                TreeListItem::new("two", "Two")
                    .selected(true)
                    .on_click(log("two"))
                    .item(TreeListItem::new("child", "Child")),
            ])
        }
    });
    // Tab lands on the selected row.
    assert_eq!(tree_focus(cx).as_deref(), Some("Two"));
    press_settled(cx, "enter");
    press_settled(cx, "up");
    assert_eq!(tree_focus(cx).as_deref(), Some("One"));
    press_settled(cx, "space");
    assert_eq!(*clicked.borrow(), ["two", "one"]);
    assert_eq!(tree_rows(cx), ["One", "Off", "Two"]);
    press_settled(cx, "o");
    assert_eq!(
        tree_focus(cx).as_deref(),
        Some("One"),
        "typing skips it too"
    );
}

#[gpui::test]
fn a_tree_is_one_tab_stop(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .child(files())
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    press_settled(cx, "tab");
    press_settled(cx, "down");
    press_settled(cx, "down");
    assert_eq!(tree_focus(cx).as_deref(), Some("button.rs"));
    press_settled(cx, "tab");
    let after = cx.update(|window, _| window.find_by_label("After").focused());
    assert_eq!(after, Some(true));
    // Tab comes back to the row it left.
    press_settled(cx, "shift-tab");
    assert_eq!(tree_focus(cx).as_deref(), Some("button.rs"));
}

#[gpui::test]
fn collapsing_a_tree_row_takes_the_focus_it_hides(cx: &mut TestAppContext) {
    let expanded = Rc::new(Cell::new(true));
    let cx = mount_tree(cx, {
        let expanded = expanded.clone();
        move || {
            TreeList::new("tree").items([
                TreeListItem::new("a", "A").expanded(expanded.get()).item(
                    TreeListItem::new("b", "B")
                        .expanded(true)
                        .item(TreeListItem::new("c", "C")),
                ),
                TreeListItem::new("d", "D"),
            ])
        }
    });
    press_settled(cx, "down");
    press_settled(cx, "down");
    assert_eq!(tree_focus(cx).as_deref(), Some("C"));
    // The data collapses the outer row.
    expanded.set(false);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(tree_rows(cx), ["A", "D"]);
    assert_eq!(tree_focus(cx).as_deref(), Some("A"));
    // What the user toggles then wins over the data.
    press_settled(cx, "right");
    assert_eq!(tree_rows(cx), ["A", "B", "C", "D"]);
    expanded.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    press_settled(cx, "left");
    expanded.set(false);
    cx.update(|window, _| window.refresh());
    settle(cx);
    expanded.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(tree_rows(cx), ["A", "D"]);
}

#[gpui::test]
fn a_tree_link_opens_from_its_row_or_only_its_label(cx: &mut TestAppContext) {
    let cx = mount_tree(cx, || {
        TreeList::new("nav").items([
            TreeListItem::new("start", "Start").href("https://example.com/start"),
            TreeListItem::new("guides", "Guides")
                .href("https://example.com/guides")
                .end_content(Badge::new("4"))
                .item(TreeListItem::new("theme", "Theming")),
            TreeListItem::new("bad", "Bad").href("javascript:alert(1)"),
        ])
    });
    // Past the end of the row's content, in its padding.
    click(cx, 296.0, 19.0);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/start")
    );
    // A row that also expands does that instead, except on its label.
    click(cx, 296.0, 57.0);
    settle(cx);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/start")
    );
    assert_eq!(tree_rows(cx), ["Start", "Guides", "Theming", "Bad"]);
    click(cx, 60.0, 57.0);
    settle(cx);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/guides")
    );
    assert_eq!(tree_rows(cx), ["Start", "Guides", "Theming", "Bad"]);
    click(cx, 60.0, 133.0);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/guides")
    );
    press_settled(cx, "home");
    press_settled(cx, "enter");
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/start")
    );
}

/// A command palette behind a button, and what it reported.
#[derive(Clone, Default)]
struct PaletteLog {
    open: Rc<Cell<bool>>,
    /// Each pick and each request to close, in order.
    events: Rc<RefCell<Vec<String>>>,
}

fn mount_palette<'a>(
    cx: &'a mut TestAppContext,
    log: &PaletteLog,
    build: impl Fn() -> CommandPalette + 'static,
) -> &'a mut VisualTestContext {
    let log = log.clone();
    let cx = mount_in_root(cx, move || {
        let (open, picks, closes) = (log.open.clone(), log.clone(), log.clone());
        div()
            .child(Button::new("opener", "Open").on_click(move |_, _, _| open.set(true)))
            .child(
                build()
                    .open(log.open.get())
                    .on_value_change(move |value, _, _| {
                        picks.events.borrow_mut().push(value.to_string());
                    })
                    .on_open_change(move |open, _, _| {
                        closes.events.borrow_mut().push(format!("open: {open}"));
                        closes.open.set(*open);
                    }),
            )
            .into_any_element()
    });
    activate(cx);
    settle_palette(cx);
    cx
}

/// Lets a palette take or give back focus, which takes a frame after it
/// draws.
fn settle_palette(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
    }
}

fn type_text(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_input(text);
    settle_palette(cx);
}

/// The names of the commands listed, from the top.
fn commands(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| {
        window
            .find_all_by_role(Role::ListBoxOption)
            .iter()
            .map(|row| row.label().unwrap_or_default().to_owned())
            .collect()
    })
}

fn announces(cx: &mut VisualTestContext, text: &str) -> bool {
    accessibility_nodes(cx)
        .iter()
        .any(|(label, _)| label.contains(text))
}

fn places() -> CommandPalette {
    CommandPalette::new(
        "palette",
        [
            SearchableItem::new("help", "Help"),
            SearchableItem::new("new", "New file").group("File"),
            SearchableItem::new("home", "Home").group("Go to"),
            SearchableItem::new("open", "Open file")
                .group("File")
                .keywords(["document"]),
        ],
    )
}

#[gpui::test]
fn a_command_palette_opens_filters_and_picks_by_keyboard(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    let cx = mount_palette(cx, &log, places);
    assert!(commands(cx).is_empty());
    press(cx, "tab");
    press(cx, "enter");
    settle_palette(cx);
    // By group as each first appears, then the commands without one.
    assert_eq!(commands(cx), ["New file", "Open file", "Home", "Help"]);

    press(cx, "enter");
    assert!(log.events.borrow().is_empty(), "nothing is highlighted yet");

    type_text(cx, "docu");
    assert_eq!(commands(cx), ["Open file"]);
    assert!(announces(cx, "1 result"));
    for _ in 0..4 {
        press(cx, "backspace");
    }
    settle_palette(cx);
    assert_eq!(commands(cx).len(), 4);
    type_text(cx, "h");
    assert_eq!(commands(cx), ["Home", "Help"]);
    press(cx, "down");
    press(cx, "down");
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(*log.events.borrow(), ["help", "open: false"]);
    assert!(commands(cx).is_empty());

    press(cx, "enter");
    settle_palette(cx);
    assert!(log.open.get(), "focus went back to the button");
    assert_eq!(commands(cx).len(), 4, "it opens with nothing typed");
}

#[gpui::test]
fn command_palette_keys_stop_at_the_ends(cx: &mut TestAppContext) {
    for (keys, picked) in [
        (&["up"][..], "new"),
        (&["down"], "new"),
        (&["down", "up"], "new"),
        (&["down", "down", "down"], "home"),
        (&["pagedown", "down"], "help"),
        (&["pagedown", "up"], "home"),
        (&["pagedown", "pageup"], "new"),
        // Home and End move the caret.
        (&["down", "end"], "new"),
    ] {
        let log = PaletteLog::default();
        log.open.set(true);
        let cx = mount_palette(cx, &log, places);
        for key in keys {
            press(cx, key);
        }
        press(cx, "enter");
        assert_eq!(log.events.borrow().first().unwrap(), picked, "{keys:?}");
    }
}

#[gpui::test]
fn typing_clears_the_highlighted_command(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, places);
    press(cx, "down");
    type_text(cx, "file");
    press(cx, "enter");
    assert!(log.events.borrow().is_empty());
    // Space is typed, not a pick.
    type_text(cx, " ");
    assert_eq!(commands(cx), ["New file", "Open file"]);
    assert!(log.events.borrow().is_empty());
}

#[gpui::test]
fn a_command_palette_picks_by_pointer(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, places);
    let row = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| window.find_by_label(label).bounds().center())
    };
    // The keys go on from the row under the pointer.
    let home = row(cx, "Home");
    hover(cx, home.x.into(), home.y.into());
    press(cx, "down");
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(*log.events.borrow(), ["help", "open: false"]);

    log.open.set(true);
    settle_palette(cx);
    let open = row(cx, "Open file");
    click(cx, open.x.into(), open.y.into());
    assert_eq!(log.events.borrow()[2..], ["open", "open: false"]);
}

#[gpui::test]
fn a_command_palette_closes_without_a_pick(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, places);
    type_text(cx, "home");
    press(cx, "escape");
    settle_palette(cx);
    assert_eq!(*log.events.borrow(), ["open: false"]);
    log.open.set(true);
    settle_palette(cx);
    assert_eq!(commands(cx).len(), 4, "what was typed is gone");
    click(cx, 2.0, 299.0);
    settle_palette(cx);
    assert_eq!(*log.events.borrow(), ["open: false", "open: false"]);
    assert!(commands(cx).is_empty());
}

#[gpui::test]
fn a_command_palette_opens_on_its_value(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || places().value("home"));
    press(cx, "down");
    press(cx, "enter");
    assert_eq!(log.events.borrow().first().unwrap(), "help");
}

#[gpui::test]
fn command_palette_keys_scroll_to_the_highlighted_command(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || {
        let items = (1..=30).map(|n| SearchableItem::new(format!("c{n}"), format!("Command {n}")));
        CommandPalette::new("palette", items).max_height(px(260.0))
    });
    let top = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| f32::from(window.find_by_label(label).bounds().top()))
    };
    let (first, last) = (top(cx, "Command 1"), top(cx, "Command 30"));
    assert!(last - first > 260.0, "they do not all fit");
    press(cx, "pagedown");
    settle_palette(cx);
    assert!(top(cx, "Command 30") < first + 200.0, "the last one shows");
    press(cx, "pageup");
    settle_palette(cx);
    // Its top meets the view's, past the list's own padding.
    assert_eq!(first - top(cx, "Command 1"), 4.0);
}

/// A search that answers with its query after `delay` milliseconds, a
/// shorter one the longer the query.
fn slow_search(delay: u64) -> SearchSource {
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

#[gpui::test]
fn a_command_palette_shows_the_newest_search(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || {
        CommandPalette::new("palette", slow_search(600))
    });
    assert_eq!(
        commands(cx),
        ["Alpha", "Beta"],
        "a ready answer shows at once"
    );
    type_text(cx, "b");
    assert_eq!(commands(cx), ["Beta"], "the last results narrow meanwhile");
    assert!(!announces(cx, "Loading"), "a quick search says nothing");
    wait(cx, 200);
    assert!(announces(cx, "Loading"));
    // "be" answers before "b" would have.
    type_text(cx, "e");
    wait(cx, 300);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Found be"]);
    assert!(!announces(cx, "Loading"));
    wait(cx, 1000);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Found be"], "the older answer is dropped");
}

#[gpui::test]
fn closing_a_command_palette_drops_its_search(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || {
        CommandPalette::new("palette", slow_search(600))
    });
    type_text(cx, "b");
    press(cx, "escape");
    settle_palette(cx);
    log.open.set(true);
    settle_palette(cx);
    wait(cx, 1000);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Alpha", "Beta"]);
}

#[gpui::test]
fn a_new_version_searches_again(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let (version, searches) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let cx = mount_palette(cx, &log, {
        let (version, searches) = (version.clone(), searches.clone());
        move || {
            let searches = searches.clone();
            let source = SearchSource::search(move |_, _, _| {
                searches.set(searches.get() + 1);
                gpui_asterism::Task::ready(vec![SearchableItem::new("n", "Item")])
            });
            CommandPalette::new("palette", source.version(version.get()))
        }
    });
    settle_palette(cx);
    assert_eq!(searches.get(), 1, "a frame does not search again");
    version.set(1);
    settle_palette(cx);
    assert_eq!(searches.get(), 2);
}

/// A typeahead's value, and what it reported.
#[derive(Clone, Default)]
struct TypeaheadLog {
    value: Rc<RefCell<Option<SearchableItem>>>,
    /// Each value, query and opening, in order.
    events: Rc<RefCell<Vec<String>>>,
}

impl TypeaheadLog {
    fn with(label: &str) -> Self {
        let log = Self::default();
        *log.value.borrow_mut() = Some(SearchableItem::new(label.to_lowercase(), label.to_owned()));
        log
    }

    fn take(&self) -> Vec<String> {
        self.events.take()
    }

    fn label(&self) -> Option<String> {
        self.value
            .borrow()
            .as_ref()
            .map(|value| value.label().to_string())
    }
}

/// The field at the window's top-left corner, its frame from y 24 to 56, over
/// a button.
fn mount_typeahead<'a>(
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

fn team() -> Vec<SearchableItem> {
    vec![
        SearchableItem::new("ada", "Ada"),
        SearchableItem::new("alan", "Alan"),
        SearchableItem::new("grace", "Grace"),
        SearchableItem::new("barbara", "Barbara").keywords(["alias"]),
    ]
}

/// Types, and waits for the search's delay.
fn search_for(cx: &mut VisualTestContext, text: &str) {
    type_text(cx, text);
    wait(cx, 150);
    settle_palette(cx);
}

const TYPEAHEAD: (f32, f32) = (150.0, 40.0);
/// The clear button at the end of the field.
const TYPEAHEAD_CLEAR: (f32, f32) = (241.0, 40.0);

#[gpui::test]
fn a_typeahead_searches_picks_and_clears_by_keyboard(cx: &mut TestAppContext) {
    let log = TypeaheadLog::default();
    let cx = mount_typeahead(cx, &log, team(), |field| field);
    press(cx, "tab");
    type_text(cx, "a");
    assert!(commands(cx).is_empty(), "the search waits for its delay");
    wait(cx, 150);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Ada", "Alan", "Grace", "Barbara"]);
    assert!(announces(cx, "4 results"));
    type_text(cx, "l");
    wait(cx, 150);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Alan", "Barbara"]);
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(log.label().as_deref(), Some("Alan"));
    assert_eq!(
        log.take(),
        [
            "query: a",
            "open: true",
            "query: al",
            "value: Alan",
            "query: ",
            "open: false"
        ]
    );
    // The value took focus, and Backspace on it clears.
    assert_eq!(
        focused_of(cx, Role::Button).as_deref(),
        Some("Assignee Alan")
    );
    press(cx, "backspace");
    settle_palette(cx);
    assert_eq!(log.take(), ["value: none"]);
    assert!(announces(cx, "Cleared Alan"));
    // Typing goes on in the field.
    search_for(cx, "gr");
    assert_eq!(commands(cx), ["Grace"]);
}

#[gpui::test]
fn an_autofocused_typeahead_focuses_its_value_once(cx: &mut TestAppContext) {
    let log = TypeaheadLog::with("Ada");
    let cx = mount_typeahead(cx, &log, team(), |field| field.autofocus(true));
    assert_eq!(
        focused_of(cx, Role::Button).as_deref(),
        Some("Assignee Ada")
    );
    // The app clears the value once focus is elsewhere, where it stays.
    press(cx, "tab");
    press(cx, "tab");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("After"));
    *log.value.borrow_mut() = None;
    cx.update(|window, _| window.refresh());
    settle_palette(cx);
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("After"));
}

#[gpui::test]
fn typeahead_keys_go_around_and_to_the_ends(cx: &mut TestAppContext) {
    for (keys, picked) in [
        (&[][..], "Ada"),
        (&["down"], "Alan"),
        (&["up"], "Barbara"),
        (&["up", "down"], "Ada"),
        (&["end"], "Barbara"),
        (&["end", "home"], "Ada"),
    ] {
        let log = TypeaheadLog::default();
        let cx = mount_typeahead(cx, &log, team(), |field| field);
        press(cx, "tab");
        search_for(cx, "a");
        for key in keys {
            press(cx, key);
        }
        press(cx, "enter");
        assert_eq!(log.label().as_deref(), Some(picked), "{keys:?}");
    }
}

#[gpui::test]
fn enter_picks_only_what_answers_the_text(cx: &mut TestAppContext) {
    let log = TypeaheadLog::default();
    let cx = mount_typeahead(cx, &log, team(), |field| field);
    press(cx, "tab");
    search_for(cx, "a");
    type_text(cx, "l");
    press(cx, "enter");
    assert_eq!(log.label(), None, "the list still answers \"a\"");
    wait(cx, 150);
    settle_palette(cx);
    press(cx, "enter");
    assert_eq!(log.label().as_deref(), Some("Alan"));
}

#[gpui::test]
fn a_typeahead_edits_its_value_and_puts_it_back(cx: &mut TestAppContext) {
    let log = TypeaheadLog::with("Ada");
    let cx = mount_typeahead(cx, &log, team(), |field| field);
    let editing = |cx: &mut VisualTestContext| !is_shown(cx, "Assignee Ada");
    // On the value itself, and beside it.
    for x in [20.0, 200.0] {
        click(cx, x, TYPEAHEAD.1);
        wait(cx, 150);
        settle_palette(cx);
        assert!(editing(cx), "at {x}");
        assert_eq!(log.take(), ["query: Ada", "open: true"], "at {x}");
        assert_eq!(commands(cx), ["Ada"]);
        // Escape closes the list, then puts the value back, focused.
        press(cx, "escape");
        settle_palette(cx);
        assert!(editing(cx) && commands(cx).is_empty());
        press(cx, "escape");
        settle_palette(cx);
        assert!(!editing(cx));
        assert_eq!(
            focused_of(cx, Role::Button).as_deref(),
            Some("Assignee Ada")
        );
        assert_eq!(log.take(), ["open: false"], "nothing changed");
    }
    // The text is selected, so typing replaces it.
    press(cx, "enter");
    settle_palette(cx);
    log.take();
    search_for(cx, "g");
    assert_eq!(log.take()[0], "query: g");
    assert_eq!(commands(cx), ["Grace"]);
    // Leaving the field puts the value back too.
    press(cx, "tab");
    settle_palette(cx);
    assert!(!editing(cx) && commands(cx).is_empty());
    assert_eq!(log.label().as_deref(), Some("Ada"));
}

#[gpui::test]
fn the_clear_button_empties_a_typeahead(cx: &mut TestAppContext) {
    let log = TypeaheadLog::with("Ada");
    let cx = mount_typeahead(cx, &log, team(), |field| field);
    click(cx, TYPEAHEAD_CLEAR.0, TYPEAHEAD_CLEAR.1);
    settle_palette(cx);
    assert_eq!(log.take(), ["value: none"], "it does not edit the value");
    search_for(cx, "gr");
    assert_eq!(commands(cx), ["Grace"], "the field has focus");
}

#[gpui::test]
fn backspace_edits_the_value_of_a_typeahead_without_a_clear_button(cx: &mut TestAppContext) {
    let log = TypeaheadLog::with("Ada");
    let cx = mount_typeahead(cx, &log, team(), |field| field.has_clear(false));
    press(cx, "tab");
    press(cx, "backspace");
    settle_palette(cx);
    assert_eq!(log.label().as_deref(), Some("Ada"));
    assert_eq!(log.take(), ["query: Ada"], "it edits the value instead");
}

#[gpui::test]
fn a_typeahead_picks_by_pointer_and_closes_on_a_press_elsewhere(cx: &mut TestAppContext) {
    let log = TypeaheadLog::default();
    let cx = mount_typeahead(cx, &log, team(), |field| field);
    click(cx, TYPEAHEAD.0, TYPEAHEAD.1);
    search_for(cx, "a");
    let row = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| window.find_by_label(label).bounds().center())
    };
    click(cx, 290.0, 290.0);
    settle_palette(cx);
    assert!(commands(cx).is_empty());
    assert_eq!(log.label(), None);
    // A press in the field lists what it found again.
    click(cx, TYPEAHEAD.0, TYPEAHEAD.1);
    settle_palette(cx);
    assert_eq!(commands(cx).len(), 4);
    let grace = row(cx, "Grace");
    click(cx, grace.x.into(), grace.y.into());
    settle_palette(cx);
    assert_eq!(log.label().as_deref(), Some("Grace"));
    assert!(commands(cx).is_empty());
}

#[gpui::test]
fn a_typeahead_lists_entries_on_focus(cx: &mut TestAppContext) {
    let log = TypeaheadLog::default();
    let cx = mount_typeahead(cx, &log, team(), |field| {
        field.has_entries_on_focus(true).max_menu_items(2)
    });
    press(cx, "tab");
    settle_palette(cx);
    assert_eq!(commands(cx), ["Ada", "Alan"]);
    search_for(cx, "a");
    assert!(announces(cx, "4 results"), "those not shown count");
    press(cx, "tab");
    settle_palette(cx);
    assert!(commands(cx).is_empty());
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("After"));
}

#[gpui::test]
fn a_typeahead_says_when_nothing_matches(cx: &mut TestAppContext) {
    let log = TypeaheadLog::default();
    let cx = mount_typeahead(cx, &log, team(), |field| field.min_query_length(2));
    press(cx, "tab");
    search_for(cx, "x");
    assert!(!announces(cx, "No results found"), "\"x\" is not searched");
    search_for(cx, "y");
    assert!(announces(cx, "No results found"));
    press(cx, "enter");
    assert_eq!(log.label(), None);
}

#[gpui::test]
fn a_typeahead_shows_the_newest_search(cx: &mut TestAppContext) {
    let log = TypeaheadLog::default();
    let cx = mount_typeahead(cx, &log, slow_search(600), |field| {
        field.debounce(Duration::ZERO)
    });
    press(cx, "tab");
    type_text(cx, "b");
    type_text(cx, "e");
    assert!(announces(cx, "Loading"));
    wait(cx, 300);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Found be"]);
    wait(cx, 1000);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Found be"], "the older answer is dropped");
    // Escape drops a search with the list, and Down runs it again.
    type_text(cx, "t");
    press(cx, "escape");
    press(cx, "escape");
    wait(cx, 1000);
    settle_palette(cx);
    assert!(commands(cx).is_empty());
    press(cx, "down");
    wait(cx, 200);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Found bet"]);
}

#[gpui::test]
fn a_disabled_typeahead_keeps_its_value(cx: &mut TestAppContext) {
    let log = TypeaheadLog::with("Ada");
    let cx = mount_typeahead(cx, &log, team(), |field| field.disabled(true));
    click(cx, 20.0, TYPEAHEAD.1);
    click(cx, TYPEAHEAD_CLEAR.0, TYPEAHEAD_CLEAR.1);
    press(cx, "tab");
    press(cx, "backspace");
    press(cx, "enter");
    settle_palette(cx);
    assert!(log.take().is_empty());
    assert_eq!(log.label().as_deref(), Some("Ada"));
}

#[gpui::test]
fn a_typeahead_status_button_does_not_edit_the_value(cx: &mut TestAppContext) {
    let log = TypeaheadLog::with("Ada");
    let cx = mount_typeahead(cx, &log, team(), |field| {
        field
            .has_clear(false)
            .status(InputStatus::error("Ada is away"))
            .status_variant(FieldStatusVariant::Tooltip)
    });
    click(cx, TYPEAHEAD_CLEAR.0, TYPEAHEAD_CLEAR.1);
    settle_palette(cx);
    assert!(log.take().is_empty());
}

#[gpui::test]
fn keys_on_a_selectors_clear_button_are_its_own(cx: &mut TestAppContext) {
    for multiple in [false, true] {
        for key in ["enter", "space", "down"] {
            let cleared = Rc::new(Cell::new(0));
            let counted = cleared.clone();
            let cx = mount_in_root(cx, move || {
                let counted = counted.clone();
                let clear = move || counted.set(counted.get() + 1);
                if multiple {
                    MultiSelector::new("f", "F")
                        .options(["One", "Two"])
                        .value(["One"])
                        .has_clear(true)
                        .on_change(move |_, _, _| clear())
                        .into_any_element()
                } else {
                    Selector::new("f", "F")
                        .options(["One", "Two"])
                        .value("One")
                        .has_clear(true)
                        .on_clear(move |(), _, _| clear())
                        .into_any_element()
                }
            });
            activate(cx);
            press(cx, "tab");
            press(cx, "tab");
            press(cx, key);
            settle_layers(cx);
            assert_eq!(open_layers(cx), 0, "{key} opens no list ({multiple})");
            let clears = usize::from(key != "down");
            assert_eq!(cleared.get(), clears, "{key} ({multiple})");
        }
    }
}

#[gpui::test]
fn tab_reaches_the_message_behind_a_status_icon(cx: &mut TestAppContext) {
    fn status() -> InputStatus {
        InputStatus::error("Look again")
    }
    const TIP: FieldStatusVariant = FieldStatusVariant::Tooltip;
    let fields: [(&str, fn() -> AnyElement); 9] = [
        ("text", || {
            TextInput::new("f", "F")
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
        ("area", || {
            TextArea::new("f", "F")
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
        ("number", || {
            NumberInput::new("f", "F")
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
        ("date", || {
            DateInput::new("f", "F")
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
        ("time", || {
            TimeInput::new("f", "F")
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
        ("file", || {
            FileInput::new("f", "F")
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
        ("selector", || {
            Selector::new("f", "F")
                .options(["One", "Two"])
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
        ("typeahead", || {
            Typeahead::new("f", "F", vec![SearchableItem::new("one", "One")])
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
        ("tokenizer", || {
            Tokenizer::new("f", "F", vec![SearchableItem::new("one", "One")])
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
    ];
    for (name, field) in fields {
        let cx = mount_in_root(cx, field);
        activate(cx);
        let focused = |cx: &mut VisualTestContext| {
            cx.update(|window, _| {
                window
                    .try_find_by_label("Error details")
                    .is_some_and(|button| button.focused() == Some(true))
            })
        };
        // Past the field and the buttons in it.
        for _ in 0..3 {
            if !focused(cx) {
                press(cx, "tab");
                settle(cx);
            }
        }
        assert!(focused(cx), "{name}");
        wait(cx, 50);
        let shown = gpui_asterism::aria::texts_drawn(|| {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        });
        assert!(shown.contains(&"Look again".into()), "{name}: {shown:?}");
        // Enter is the button's: no list or calendar opens.
        let open = open_layers(cx);
        press(cx, "enter");
        settle_layers(cx);
        assert_eq!(open_layers(cx), open, "{name}");
        assert!(focused(cx), "{name} keeps focus");
    }
}

/// A tokenizer's items, and what it reported.
#[derive(Clone, Default)]
struct TokenizerLog {
    value: Rc<RefCell<Vec<SearchableItem>>>,
    /// Each change, query, opening and focus move, in order.
    events: Rc<RefCell<Vec<String>>>,
    /// Whether the app leaves out what it is told to add or remove.
    refuses: Rc<Cell<bool>>,
}

impl TokenizerLog {
    fn with(labels: &[&str]) -> Self {
        let log = Self::default();
        *log.value.borrow_mut() = labels
            .iter()
            .map(|label| SearchableItem::new(label.to_lowercase(), (*label).to_owned()))
            .collect();
        log
    }

    fn take(&self) -> Vec<String> {
        self.events.take()
    }

    /// The changes alone.
    fn changes(&self) -> Vec<String> {
        let kinds = ["Add ", "Create ", "Remove "];
        let mut events = self.take();
        events.retain(|event| kinds.iter().any(|kind| event.starts_with(kind)));
        events
    }

    fn labels(&self) -> Vec<String> {
        let value = self.value.borrow();
        value.iter().map(|item| item.label().to_string()).collect()
    }
}

/// The field at the window's top-left corner, its frame from y 24 to 56 when
/// its tokens fit on a line, over a button.
fn mount_tokenizer<'a>(
    cx: &'a mut TestAppContext,
    log: &TokenizerLog,
    source: impl Into<SearchSource> + Clone + 'static,
    configure: impl Fn(Tokenizer) -> Tokenizer + 'static,
) -> &'a mut VisualTestContext {
    let log = log.clone();
    let cx = mount_in_root(cx, move || {
        let (held, note) = (log.clone(), log.events.clone());
        let noted = move |event: String| note.borrow_mut().push(event);
        let (queries, opens) = (noted.clone(), noted.clone());
        let (focused, blurred) = (noted.clone(), noted.clone());
        let field = Tokenizer::new("reviewers", "Reviewers", source.clone())
            .width(px(260.0))
            .value(log.value.borrow().clone())
            .on_change(move |change, _, _| {
                noted(format!("{:?} {}", change.kind, change.item.label()));
                if !held.refuses.get() {
                    held.value.borrow_mut().clone_from(&change.items);
                }
            })
            .on_change_query(move |query, _, _| queries(format!("query: {query}")))
            .on_open_change(move |open, _, _| opens(format!("open: {open}")))
            .on_focus(move |_, _, _| focused("focus".to_owned()))
            .on_blur(move |_, _, _| blurred("blur".to_owned()));
        div()
            .child(configure(field))
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    settle_palette(cx);
    cx
}

/// An empty field's text.
const TOKENIZER: (f32, f32) = (150.0, 40.0);

#[gpui::test]
fn a_tokenizer_adds_and_removes_by_keyboard(cx: &mut TestAppContext) {
    let log = TokenizerLog::default();
    let cx = mount_tokenizer(cx, &log, team(), |field| field);
    press(cx, "tab");
    search_for(cx, "a");
    assert_eq!(commands(cx), ["Ada", "Alan", "Grace", "Barbara"]);
    press(cx, "down");
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(
        log.take(),
        [
            "focus",
            "query: a",
            "open: true",
            "Add Alan",
            "query: ",
            "open: false"
        ]
    );
    assert!(announces(cx, "Added Alan"));
    assert!(commands(cx).is_empty());
    // Focus is still in the text, and what it holds is not listed.
    search_for(cx, "a");
    assert_eq!(commands(cx), ["Ada", "Grace", "Barbara"]);
    assert!(announces(cx, "3 results"));
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(log.labels(), ["Alan", "Ada"]);
    log.take();
    // Backspace deletes text first, then the last token.
    type_text(cx, "x");
    press(cx, "backspace");
    settle_palette(cx);
    assert_eq!(log.changes(), [""; 0]);
    press(cx, "backspace");
    settle_palette(cx);
    assert_eq!(log.changes(), ["Remove Ada"]);
    assert!(announces(cx, "Removed Ada"));
    press(cx, "backspace");
    press(cx, "backspace");
    settle_palette(cx);
    assert_eq!(log.take(), ["Remove Alan"], "then there is none left");
    press(cx, "tab");
    settle_palette(cx);
    assert_eq!(log.take(), ["blur"]);
}

#[gpui::test]
fn a_tokenizers_buttons_remove_its_items(cx: &mut TestAppContext) {
    let log = TokenizerLog::with(&["Ada", "Alan", "Grace"]);
    let cx = mount_tokenizer(cx, &log, team(), |field| field.has_clear(true));
    let (x, y) = center_of_label(cx, "Remove Alan");
    click(cx, x, y);
    settle_palette(cx);
    assert_eq!(log.changes(), ["Remove Alan"]);
    assert_eq!(log.labels(), ["Ada", "Grace"]);
    search_for(cx, "al");
    assert_eq!(commands(cx), ["Alan", "Barbara"], "focus is in the text");
    let (x, y) = center_of_label(cx, "Clear all");
    click(cx, x, y);
    settle_palette(cx);
    assert_eq!(log.changes(), ["Remove Grace"], "with the last item");
    assert!(log.labels().is_empty());
    // The list answers "al" again, which is said after.
    assert!(announces(cx, "All items removed 2 results"));
    assert!(!is_shown(cx, "Clear all"));
}

#[gpui::test]
fn a_tokenizer_offers_to_create_what_it_does_not_find(cx: &mut TestAppContext) {
    let log = TokenizerLog::with(&["Grace"]);
    let cx = mount_tokenizer(cx, &log, team(), |field| {
        field.has_create(true).min_query_length(2)
    });
    press(cx, "tab");
    for (text, listed) in [
        // Too short to search, not to create.
        ("b", &["Create \"b\""][..]),
        ("al", &["Alan", "Barbara", "Create \"al\""]),
        // Found, whatever its case, and held.
        ("ALAN", &["Alan"]),
        ("grace", &[]),
        // Blank text is found in everything, and creates nothing.
        ("  ", &["Ada", "Alan", "Barbara"]),
        (" zoe ", &["Create \"zoe\""]),
    ] {
        search_for(cx, text);
        assert_eq!(commands(cx), listed, "{text:?}");
        if text == " zoe " {
            break;
        }
        press(cx, "secondary-a");
        press(cx, "backspace");
        settle_palette(cx);
    }
    log.take();
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(log.changes(), ["Create zoe"]);
    assert_eq!(*log.value.borrow()[1].id(), *"zoe");
    assert!(announces(cx, "Added zoe"));
}

#[gpui::test]
fn a_full_tokenizer_searches_nothing(cx: &mut TestAppContext) {
    let log = TokenizerLog::with(&["Ada"]);
    let cx = mount_tokenizer(cx, &log, team(), |field| {
        field
            .max_entries(2)
            .has_entries_on_focus(true)
            .has_create(true)
    });
    press(cx, "tab");
    settle_palette(cx);
    assert_eq!(commands(cx), ["Alan", "Grace", "Barbara"]);
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(log.labels(), ["Ada", "Alan"]);
    assert!(commands(cx).is_empty(), "it takes no more");
    press(cx, "down");
    settle_palette(cx);
    assert!(commands(cx).is_empty());
    press(cx, "backspace");
    settle_palette(cx);
    assert_eq!(log.labels(), ["Ada"]);
    press(cx, "down");
    settle_palette(cx);
    assert_eq!(commands(cx), ["Alan", "Grace", "Barbara"]);
}

#[gpui::test]
fn a_tokenizers_entries_stay_open_for_another_pick(cx: &mut TestAppContext) {
    let log = TokenizerLog::default();
    let cx = mount_tokenizer(cx, &log, team(), |field| field.has_entries_on_focus(true));
    press(cx, "tab");
    settle_palette(cx);
    press(cx, "down");
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(commands(cx), ["Ada", "Grace", "Barbara"]);
    // The highlight went on to the next one.
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(log.labels(), ["Alan", "Grace"]);
    assert_eq!(commands(cx), ["Ada", "Barbara"]);
    log.take();
    // An app that does not take the pick closes the list.
    log.refuses.set(true);
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(log.changes(), ["Add Barbara"]);
    assert_eq!(log.labels(), ["Alan", "Grace"]);
}

#[gpui::test]
fn a_press_on_a_tokenizer_focuses_its_text(cx: &mut TestAppContext) {
    let log = TokenizerLog::with(&["Ada"]);
    let cx = mount_tokenizer(cx, &log, team(), |field| field);
    click(cx, TOKENIZER.0, TOKENIZER.1);
    settle_palette(cx);
    assert_eq!(log.take(), ["focus"]);
    search_for(cx, "gr");
    let (x, y) = center_of_label(cx, "Grace");
    click(cx, x, y);
    settle_palette(cx);
    assert_eq!(log.labels(), ["Ada", "Grace"]);
    assert_eq!(
        log.take(),
        [
            "query: g",
            "query: gr",
            "open: true",
            "Add Grace",
            "query: ",
            "open: false"
        ]
    );
    search_for(cx, "a");
    assert!(!commands(cx).is_empty());
    click(cx, 290.0, 290.0);
    settle_palette(cx);
    assert!(commands(cx).is_empty());
}

#[gpui::test]
fn a_disabled_tokenizer_keeps_its_items(cx: &mut TestAppContext) {
    let log = TokenizerLog::with(&["Ada", "Alan"]);
    let cx = mount_tokenizer(cx, &log, team(), |field| {
        field.disabled(true).has_clear(true).has_create(true)
    });
    assert!(!is_shown(cx, "Remove Ada") && !is_shown(cx, "Clear all"));
    click(cx, TOKENIZER.0, TOKENIZER.1);
    press(cx, "tab");
    press(cx, "backspace");
    type_text(cx, "a");
    assert_eq!(log.changes(), [""; 0]);
    assert_eq!(log.labels(), ["Ada", "Alan"]);
}

#[gpui::test]
fn a_tokenizer_shows_all_its_items_only_while_focused(cx: &mut TestAppContext) {
    for overflow in [
        TokenizerOverflowBehavior::UnfocusedInline,
        TokenizerOverflowBehavior::UnfocusedLayer,
    ] {
        let log = TokenizerLog::with(&["Ada Lovelace", "Alan Turing", "Grace Hopper"]);
        let cx = mount_tokenizer(cx, &log, team(), move |field| {
            field.token_overflow_behavior(overflow)
        });
        let below = |cx: &mut VisualTestContext| center_of_label(cx, "After").1;
        let closed = below(cx);
        assert!(is_shown(cx, "Remove Ada Lovelace"));
        assert!(!is_shown(cx, "Remove Grace Hopper"), "{overflow:?}");
        click(cx, 250.0, TOKENIZER.1);
        settle_palette(cx);
        assert!(is_shown(cx, "Remove Grace Hopper"), "{overflow:?}");
        let moves = below(cx) > closed;
        assert_eq!(
            moves,
            overflow == TokenizerOverflowBehavior::UnfocusedInline,
            "{overflow:?}"
        );
        press(cx, "backspace");
        settle_palette(cx);
        assert_eq!(log.changes(), ["Remove Grace Hopper"], "{overflow:?}");
        assert_eq!(log.labels().len(), 2);
        press(cx, "tab");
        settle_palette(cx);
        assert_eq!(below(cx), closed, "{overflow:?}");
    }
}

#[gpui::test]
fn a_tokenizers_own_tokens_remove_themselves(cx: &mut TestAppContext) {
    let log = TokenizerLog::with(&["Ada", "Alan"]);
    let cx = mount_tokenizer(cx, &log, team(), |field| {
        field.render_token(|item, remove, _, _| {
            Button::new(item.id().clone(), format!("Drop {}", item.label()))
                .on_click(move |_, window, cx| remove(window, cx))
        })
    });
    let (x, y) = center_of_label(cx, "Drop Ada");
    click(cx, x, y);
    settle_palette(cx);
    assert_eq!(log.changes(), ["Remove Ada"]);
    search_for(cx, "gr");
    assert_eq!(commands(cx), ["Grace"], "focus is in the text");
}

#[gpui::test]
fn a_tokenizer_in_a_group_scrolls_to_its_text(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, move || {
        let held = ["Ada Lovelace", "Alan Turing", "Grace Hopper"]
            .map(|name| SearchableItem::new(name, name));
        let field = Tokenizer::new("reviewers", "People", team()).value(held);
        div()
            .w(px(280.0))
            .child(
                InputGroup::new("group", "Reviewers")
                    .child(field)
                    .child(Button::new("invite", "Invite")),
            )
            .into_any_element()
    });
    activate(cx);
    settle_palette(cx);
    let (first, row) = center_of_label(cx, "Remove Ada Lovelace");
    assert!(
        center_of_label(cx, "Invite").0 < 280.0,
        "it keeps its width"
    );
    press(cx, "tab");
    settle_palette(cx);
    let (scrolled, still) = center_of_label(cx, "Remove Ada Lovelace");
    assert!(scrolled < first, "{scrolled} < {first}");
    assert_eq!(still, row, "on one line");
}

/// Presses the left button at `from`, moves to `to` and lets go.
fn drag(cx: &mut VisualTestContext, from: (f32, f32), to: (f32, f32)) {
    let at = |(x, y)| point(px(x), px(y));
    cx.simulate_mouse_down(at(from), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(at(to), Some(MouseButton::Left), Modifiers::default());
    cx.simulate_mouse_up(at(to), MouseButton::Left, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn selected(cx: &mut VisualTestContext) -> String {
    cx.update(gpui_asterism::base::TextSelection::selected_text)
}

/// A selectable heading and paragraph, 40px tall each, around a paragraph
/// that is not selectable.
fn selectable_texts() -> AnyElement {
    let row = || div().h(px(40.0));
    div()
        .child(row().child(Heading::new(3, "Release notes").selectable("title")))
        .child(row().child(Text::new("Not this one")))
        .child(row().child(Text::new("Faster lists").selectable("body")))
        .into_any_element()
}

#[gpui::test]
fn selectable_text_is_dragged_over_and_copied(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, selectable_texts);
    drag(cx, (1.0, 10.0), (290.0, 10.0));
    assert_eq!(selected(cx), "Release notes");
    press(cx, "secondary-c");
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("Release notes"));

    click(cx, 290.0, 200.0);
    assert_eq!(selected(cx), "", "a press elsewhere lets go");

    drag(cx, (1.0, 50.0), (290.0, 50.0));
    assert_eq!(selected(cx), "", "text is not selectable unless asked");
}

#[gpui::test]
fn a_selection_runs_across_selectable_texts(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, selectable_texts);
    drag(cx, (1.0, 10.0), (290.0, 90.0));
    assert_eq!(selected(cx), "Release notes\nFaster lists");
}

#[gpui::test]
fn a_selection_stays_in_the_region_it_starts_in(cx: &mut TestAppContext) {
    fn rows(names: [&'static str; 2]) -> impl Iterator<Item = gpui::Div> {
        names
            .into_iter()
            .map(|name| div().h(px(40.0)).child(Text::new(name).selectable(name)))
    }
    let cx = mount_in_root(cx, || {
        div()
            .flex()
            .size_full()
            .child(div().w(px(90.0)).h_full().child(
                gpui_asterism::ChatLayout::new("chat", div()).children(rows(["Hello", "Bye"])),
            ))
            .child(
                div().w(px(180.0)).h_full().child(
                    Layout::new()
                        .start(
                            LayoutPanel::new()
                                .width(px(90.0))
                                .padding(SpacingStep::S0)
                                .children(rows(["Files", "Trash"])),
                        )
                        .content(
                            LayoutContent::new()
                                .padding(SpacingStep::S0)
                                .children(rows(["Title", "Body"])),
                        ),
                ),
            )
            .into_any_element()
    });
    for (left, text) in [
        (0.0, "Hello\nBye"),
        (90.0, "Files\nTrash"),
        (180.0, "Title\nBody"),
    ] {
        drag(cx, (left + 1.0, 10.0), (left + 85.0, 50.0));
        assert_eq!(selected(cx), text);
    }
}

#[gpui::test]
fn a_double_click_selects_a_word(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, selectable_texts);
    let at = point(px(8.0), px(90.0));
    for click_count in 1..=2 {
        cx.simulate_event(gpui::MouseDownEvent {
            position: at,
            click_count,
            ..Default::default()
        });
        cx.simulate_event(gpui::MouseUpEvent {
            position: at,
            click_count,
            ..Default::default()
        });
    }
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(selected(cx), "Faster");
}

#[gpui::test]
fn selecting_text_in_a_card_does_not_click_it(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            ClickableCard::new("team", "Team")
                .w(px(240.0))
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .child(Text::new("Design systems").selectable("name"))
                .into_any_element()
        }
    });
    let text = (18.0, 26.0);
    drag(cx, text, (200.0, 26.0));
    assert_eq!(selected(cx), "Design systems");
    assert_eq!(clicks.get(), 0);

    click(cx, text.0, text.1);
    assert_eq!(clicks.get(), 1, "a plain click still opens the card");
}

/// Lines of code, ending in a line break as a file does.
const CODE: &str = "[\n  1,\n  2,\n  3,\n  4,\n  5,\n  6,\n  7\n]\n";

/// A view whose components report to it with `cx.listener`.
struct Listening {
    heard: Vec<String>,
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

#[gpui::test]
fn a_view_listens_to_every_kind_of_handler(cx: &mut TestAppContext) {
    cx.update(gpui_asterism::init);
    let (view, cx) = cx.add_window_view(|_, _| Listening { heard: Vec::new() });
    draw(cx);
    activate(cx);
    click(cx, FIELD.0, FIELD.1);
    press(cx, "enter");
    cx.update(|window, cx| window.blur(cx));
    draw(cx);
    let heard = view.read_with(cx, |view, _| view.heard.clone());
    // A list with nothing above it is at its top from the start.
    assert_eq!(heard, ["top", "focus", "enter Some(5.0)", "blur"]);
}

/// A language of the app's, written where the view draws, reads each code
/// once, and a Markdown's fence picks the last listed that answers to it.
#[gpui::test]
fn an_apps_language_reads_code_once_until_it_changes(cx: &mut TestAppContext) {
    let read = Rc::new(RefCell::new(Vec::new()));
    let code = Rc::new(Cell::new("a=1"));
    let cx = mount_in_root(cx, {
        let (read, code) = (read.clone(), code.clone());
        move || {
            let language = |name: &'static str| {
                let read = read.clone();
                gpui_asterism::CodeLanguage::new(name, move |code| {
                    read.borrow_mut().push(format!("{name}: {code}"));
                    [(0..1, gpui_asterism::CodeTokenKind::Property)]
                })
            };
            div()
                .child(CodeBlock::new("config", code.get()).language(language("ini")))
                .child(
                    Markdown::new("doc", "```rust\nfn\n```\n\n```cfg\nb=2\n```").code_languages([
                        language("first").identifiers(["cfg"]),
                        language("last").identifiers(["cfg"]),
                    ]),
                )
                .into_any_element()
        }
    });
    settle(cx);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(*read.borrow(), ["ini: a=1", "last: b=2"]);
    code.set("a=2");
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(read.borrow()[2..], ["ini: a=2"]);
}

#[gpui::test]
fn a_code_block_copies_its_code_and_shows_it_was_copied(cx: &mut TestAppContext) {
    let copies = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let copies = copies.clone();
        move || {
            let copies = copies.clone();
            CodeBlock::new("config", CODE)
                .language("json")
                .line_numbers(true)
                .on_copy(move |code, _, _| {
                    assert_eq!(code, CODE);
                    copies.set(copies.get() + 1);
                })
                .into_any_element()
        }
    });
    let labelled = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| window.find_all_by_label(label).len())
    };
    assert_eq!(labelled(cx, "Copied"), 0);
    let (x, y) = center_of_label(cx, "Copy code");
    click(cx, x, y);
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some(CODE), "all of it, as given");
    assert_eq!(copies.get(), 1);
    assert!(labelled(cx, "Copied") > 0, "the button says it copied");
    wait(cx, 1600);
    assert_eq!(labelled(cx, "Copied"), 0, "and turns back");
}

#[gpui::test]
fn selected_code_leaves_out_its_line_numbers(cx: &mut TestAppContext) {
    for wrapped in [false, true] {
        let cx = mount_in_root(cx, move || {
            CodeBlock::new("config", "{\n  \"a\": 1\n}")
                .line_numbers(true)
                .copy_button(false)
                .wrapped(wrapped)
                .width(px(280.0))
                .into_any_element()
        });
        // From the first line's number to past the end of the last line.
        drag(cx, (4.0, 16.0), (250.0, 70.0));
        assert_eq!(selected(cx), "{\n  \"a\": 1\n}", "wrapped: {wrapped}");
    }
}

#[gpui::test]
fn a_diff_is_selected_without_its_markers_and_copied_with_them(cx: &mut TestAppContext) {
    const DIFF: &str = "@@ -1 +1 @@\n-\"a\": 1\n+\"a\": 2\n";
    let cx = mount_in_root(cx, || {
        CodeBlock::new("config", DIFF)
            .language("json")
            .diff(true)
            .collapsible(true)
            .collapsible_threshold(1)
            .width(px(280.0))
            .into_any_element()
    });
    activate(cx);
    cx.run_until_parked();
    // From the first line's marker to the end of the last line, and to below
    // the text.
    for end in [(80.0, 90.0), (250.0, 98.0)] {
        drag(cx, (20.0, 60.0), end);
        assert_eq!(selected(cx), "@@ -1 +1 @@\n\"a\": 1\n\"a\": 2");
    }
    let named = nodes_with_role(cx, "Button");
    assert!(named.iter().any(|aria| aria["label"] == "json diff"));
    let (x, y) = center_of_label(cx, "Copy code");
    click(cx, x, y);
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some(DIFF));
}

/// Only the lines in view are laid out; what is selected can start and end
/// at others.
#[gpui::test]
fn long_code_is_selected_across_lines_out_of_view(cx: &mut TestAppContext) {
    use gpui::{MouseDownEvent, ScrollEvent};

    let code: String = (1..=500).map(|n| format!("line_{n:03} end\n")).collect();
    let cx = mount_in_root(cx, {
        let code = code.clone();
        move || {
            CodeBlock::new("long", code.clone())
                .copy_button(false)
                .line_numbers(true)
                .max_height(px(100.0))
                .width(px(280.0))
                .into_any_element()
        }
    });
    activate(cx);
    cx.run_until_parked();
    let (from, to) = (point(px(4.0), px(20.0)), point(px(270.0), px(60.0)));
    let wheel = |cx: &mut VisualTestContext, y: f32| {
        cx.simulate_event(ScrollEvent {
            position: to,
            delta: ScrollDelta::Pixels(point(px(0.0), px(y))),
            ..ScrollEvent::default()
        });
        settle(cx);
    };
    let left = MouseButton::Left;
    cx.simulate_mouse_down(from, left, Modifiers::default());
    cx.simulate_mouse_move(from + point(px(0.0), px(20.0)), left, Modifiers::default());
    wheel(cx, -4000.0);
    cx.simulate_mouse_move(to, left, Modifiers::default());
    cx.simulate_mouse_up(to, left, Modifiers::default());
    settle(cx);
    let far = selected(cx);
    assert!(far.starts_with("line_001 end\nline_002"), "{far}");
    assert!(far.lines().count() > 150 && far.ends_with(" end"), "{far}");
    assert!(code.contains(&far));
    wheel(cx, 9000.0);
    assert_eq!(selected(cx), far, "with its end out of view");

    let click = |click_count| MouseDownEvent {
        position: point(px(75.0), px(20.0)),
        button: left,
        click_count,
        ..MouseDownEvent::default()
    };
    cx.simulate_event(click(2));
    settle(cx);
    assert_eq!(selected(cx), "line_001");
    cx.simulate_event(click(3));
    settle(cx);
    assert_eq!(selected(cx).trim_end(), "line_001 end");
}

#[gpui::test]
fn a_code_block_takes_focus_only_while_it_scrolls(cx: &mut TestAppContext) {
    let max_height = Rc::new(Cell::new(None));
    let cx = mount_in_root(cx, {
        let max_height = max_height.clone();
        move || {
            CodeBlock::new("config", CODE)
                .copy_button(false)
                .when_some(max_height.get(), CodeBlock::max_height)
                .into_any_element()
        }
    });
    let ring = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let width = cx.tokens().focus.outline_width * window.scale_factor();
            window
                .rendered_scene()
                .quads
                .iter()
                .any(|quad| quad.border_widths.top.0 == width)
        })
    };
    activate(cx);
    press(cx, "tab");
    assert!(!ring(cx), "all of the code shows");
    max_height.set(Some(px(90.0)));
    // It becomes a tab stop in the frame after the one that overflows.
    for _ in 0..2 {
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
    }
    press(cx, "tab");
    assert!(ring(cx), "the code scrolls");
}

#[gpui::test]
fn a_collapsible_code_block_hides_its_code_and_keeps_its_copy_button(cx: &mut TestAppContext) {
    let code = Rc::new(RefCell::new("[\n1,\n2,\n3\n]".to_owned()));
    let cx = mount_in_root(cx, {
        let code = code.clone();
        move || {
            CodeBlock::new("config", code.borrow().clone())
                .language("json")
                .collapsible(true)
                .collapsible_threshold(4)
                .width(px(280.0))
                .into_any_element()
        }
    });
    // Whether the code is there to select, which it is not while hidden.
    let shows = |cx: &mut VisualTestContext| {
        drag(cx, (20.0, 60.0), (270.0, 135.0));
        let shows = !selected(cx).is_empty();
        click(cx, 290.0, 290.0);
        shows
    };
    let expanded = |cx: &mut VisualTestContext| {
        nodes_with_role(cx, "Button")
            .into_iter()
            .find(|aria| aria["label"] == "json")
            .map(|aria| aria["expanded"].clone())
    };
    activate(cx);
    // The window hears it became active only once parked, which would end a
    // selection being dragged.
    cx.run_until_parked();
    assert!(shows(cx));
    assert_eq!(expanded(cx), Some(true.into()));

    click(cx, 60.0, 20.0);
    wait(cx, 1000);
    assert!(!shows(cx), "a click on the header hides it");
    assert_eq!(expanded(cx), Some(false.into()));

    let (x, y) = center_of_label(cx, "Copy code");
    click(cx, x, y);
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("[\n1,\n2,\n3\n]"));
    wait(cx, 1000);
    assert!(!shows(cx), "copying leaves it closed");

    press(cx, "shift-tab");
    press(cx, "enter");
    wait(cx, 1000);
    assert!(shows(cx), "Enter on the header opens it");

    click(cx, 60.0, 20.0);
    wait(cx, 1000);
    *code.borrow_mut() = "[\n1\n]".to_owned();
    cx.update(|window, _| window.refresh());
    wait(cx, 1000);
    assert!(shows(cx), "code too short to collapse always shows");
    assert_eq!(expanded(cx), None, "and has no button to open it");
}

#[gpui::test]
fn an_inline_command_palette_leaves_focus_alone(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || places().inline(true).width(px(280.0)));
    assert_eq!(commands(cx).len(), 4);
    press(cx, "down");
    press(cx, "enter");
    assert!(log.events.borrow().is_empty(), "the keys are not its own");
    let home = cx.update(|window, _| window.find_by_label("Home").bounds().center());
    click(cx, home.x.into(), home.y.into());
    assert_eq!(*log.events.borrow(), ["home", "open: false"]);
}

#[gpui::test]
fn a_long_palette_message_wraps_and_grows(cx: &mut TestAppContext) {
    let height = |cx: &mut TestAppContext, text: &'static str| {
        let measured = Rc::new(Cell::new(0.0));
        let store = measured.clone();
        mount(cx, move || {
            let store = store.clone();
            div()
                .flex()
                .flex_col()
                .w(px(240.0))
                .on_children_prepainted(move |bounds, _, _| {
                    store.set(f32::from(bounds[0].size.height));
                })
                .child(CommandPaletteEmpty::new().child(text))
                .into_any_element()
        });
        measured.get()
    };
    let one = height(cx, "Nothing");
    let two = height(cx, "Nothing matches the words you typed, so try fewer");
    assert!(two > one, "{two} > {one}");
}

fn january(day: i8) -> Date {
    Date::constant(2026, 1, day)
}

/// The value a calendar under test holds, and each one it reported.
#[derive(Clone)]
struct Picks {
    value: Rc<Cell<CalendarValue>>,
    reported: Rc<RefCell<Vec<CalendarValue>>>,
}

/// A calendar whose owner keeps what it reports, on January 15, 2026, with
/// keyboard focus on its first control.
fn mount_calendar(
    cx: &mut TestAppContext,
    value: impl Into<CalendarValue>,
    with: impl Fn(Calendar) -> Calendar + 'static,
) -> (&mut VisualTestContext, Picks) {
    let noon = std::time::UNIX_EPOCH + Duration::from_secs(1_768_478_400);
    cx.update(|cx| gpui_asterism::clock::set_now(cx, Some(noon)));
    let picks = Picks {
        value: Rc::new(Cell::new(value.into())),
        reported: Rc::default(),
    };
    let kept = picks.clone();
    let cx = mount_in_root(cx, move || {
        let picks = kept.clone();
        div()
            .flex()
            .child(
                with(Calendar::new("days").value(kept.value.get())).on_change(
                    move |value, window, _| {
                        picks.value.set(*value);
                        picks.reported.borrow_mut().push(*value);
                        window.refresh();
                    },
                ),
            )
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    press_settled(cx, "tab");
    (cx, picks)
}

/// The accessible name of the button with focus.
fn focused_button(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, _| {
        window
            .find_all_by_role(Role::Button)
            .iter()
            .find(|button| button.focused() == Some(true))
            .map(|button| button.label().unwrap().to_string())
    })
}

fn center_of(cx: &mut VisualTestContext, label: &str) -> (f32, f32) {
    let center = cx.update(|window, _| window.find_by_label(label).bounds().center());
    (center.x.into(), center.y.into())
}

fn click_label(cx: &mut VisualTestContext, label: &str) {
    let (x, y) = center_of(cx, label);
    click(cx, x, y);
    settle(cx);
}

/// The names of the months shown.
fn shown_months(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| {
        window
            .find_all_by_role(Role::Grid)
            .iter()
            .map(|grid| grid.label().unwrap().to_string())
            .collect()
    })
}

#[gpui::test]
fn a_calendar_picks_a_date_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let (cx, picks) = mount_calendar(cx, None::<Date>, |c| c);
    click_label(cx, "Tuesday, January 20, 2026");
    assert_eq!(picks.value.get().date(), Some(january(20)));
    // The days of the months around it are not picked there.
    let outside = cx.update(|window, _| window.find_by_label("Sunday, February 1, 2026").bounds());
    click(cx, outside.center().x.into(), outside.center().y.into());
    assert_eq!(picks.reported.borrow().len(), 1);
    // Clicking a day focused it.
    press_settled(cx, "right");
    press_settled(cx, "enter");
    assert_eq!(picks.value.get().date(), Some(january(21)));
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Wednesday, January 21, 2026, selected")
    );
}

#[gpui::test]
fn a_calendar_keeps_the_value_its_owner_holds(cx: &mut TestAppContext) {
    let (cx, picks) = mount_calendar(cx, january(6), |c| c);
    click_label(cx, "Tuesday, January 20, 2026");
    picks.value.set(january(6).into());
    cx.update(|window, _| window.refresh());
    settle(cx);
    center_of(cx, "Tuesday, January 6, 2026, selected");
    center_of(cx, "Tuesday, January 20, 2026");
}

#[gpui::test]
fn a_calendar_picks_a_range_in_date_order(cx: &mut TestAppContext) {
    let (cx, picks) = mount_calendar(cx, None::<DateRange>, |c| c);
    click_label(cx, "Tuesday, January 20, 2026");
    assert!(picks.reported.borrow().is_empty(), "only a first day");
    center_of(cx, "Tuesday, January 20, 2026, range start");
    click_label(cx, "Tuesday, January 13, 2026");
    let range = DateRange::new(january(13), january(20));
    assert_eq!(*picks.reported.borrow(), [CalendarValue::from(range)]);
    center_of(cx, "Tuesday, January 13, 2026, range start");
    center_of(cx, "Wednesday, January 14, 2026, in range");
    center_of(cx, "Tuesday, January 20, 2026, range end");

    // Escape lets go of a new first day, and the range is still there.
    click_label(cx, "Thursday, January 8, 2026");
    center_of(cx, "Tuesday, January 13, 2026");
    press_settled(cx, "escape");
    center_of(cx, "Tuesday, January 13, 2026, range start");
    assert_eq!(picks.reported.borrow().len(), 1);

    // The same day twice is a range of one.
    click_label(cx, "Thursday, January 8, 2026");
    click_label(cx, "Thursday, January 8, 2026, range start");
    center_of(cx, "Thursday, January 8, 2026, range start and range end");
}

#[gpui::test]
fn a_calendar_range_keeps_to_its_spans(cx: &mut TestAppContext) {
    let (cx, picks) = mount_calendar(cx, None::<DateRange>, |c| {
        c.min_range_span(3).max_range_span(5)
    });
    click_label(cx, "Tuesday, January 13, 2026");
    click_label(cx, "Wednesday, January 14, 2026");
    click_label(cx, "Sunday, January 18, 2026");
    assert!(picks.reported.borrow().is_empty(), "too short and too long");
    // Too short a range of one lets go of its day instead.
    click_label(cx, "Tuesday, January 13, 2026, range start");
    center_of(cx, "Tuesday, January 13, 2026");
    click_label(cx, "Tuesday, January 13, 2026");
    click_label(cx, "Saturday, January 17, 2026");
    let range = DateRange::new(january(13), january(17));
    assert_eq!(picks.value.get(), range.into());
}

#[gpui::test]
fn calendar_keys_move_by_day_week_month_and_year(cx: &mut TestAppContext) {
    let (cx, _) = mount_calendar(cx, january(15), |c| c);
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Thursday, January 15, 2026, selected")
    );
    for (key, day) in [
        ("left", "Wednesday, January 14, 2026"),
        ("down", "Wednesday, January 21, 2026"),
        ("home", "Sunday, January 18, 2026"),
        ("end", "Saturday, January 24, 2026"),
        ("ctrl-home", "Thursday, January 1, 2026"),
        ("ctrl-end", "Saturday, January 31, 2026"),
        // February is shorter.
        ("pagedown", "Saturday, February 28, 2026"),
        ("right", "Sunday, March 1, 2026"),
        ("up", "Sunday, February 22, 2026"),
        ("shift-pageup", "Saturday, February 22, 2025"),
        ("shift-pagedown", "Sunday, February 22, 2026"),
        ("pageup", "Thursday, January 22, 2026"),
    ] {
        press_settled(cx, key);
        assert_eq!(focused_button(cx).as_deref(), Some(day), "{key}");
    }
}

#[gpui::test]
fn calendar_keys_pass_over_disabled_days_and_stop_at_the_bounds(cx: &mut TestAppContext) {
    let (cx, picks) = mount_calendar(cx, january(16), |c| {
        c.min(january(6))
            .max(january(29))
            .date_constraint(|date| !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday))
    });
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    press_settled(cx, "right");
    let monday = "Monday, January 19, 2026";
    assert_eq!(focused_button(cx).as_deref(), Some(monday));
    press_settled(cx, "pagedown");
    assert_eq!(focused_button(cx).as_deref(), Some(monday), "past the max");
    press_settled(cx, "ctrl-home");
    press_settled(cx, "left");
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Tuesday, January 6, 2026")
    );
    click_label(cx, "Saturday, January 17, 2026");
    assert!(picks.reported.borrow().is_empty());
}

#[gpui::test]
fn a_calendar_month_is_one_tab_stop(cx: &mut TestAppContext) {
    let (cx, _) = mount_calendar(cx, None::<Date>, |c| c.min(january(1)).max(january(31)));
    // The month buttons have nowhere to go, yet keep their tab stops.
    assert_eq!(focused_button(cx).as_deref(), Some("Previous month"));
    press_settled(cx, "enter");
    assert_eq!(shown_months(cx), ["January 2026"]);
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("Next month"));
    press_settled(cx, "tab");
    let today = "Thursday, January 15, 2026";
    assert_eq!(focused_button(cx).as_deref(), Some(today));
    press_settled(cx, "right");
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("After"));
    press_settled(cx, "shift-tab");
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Friday, January 16, 2026"),
        "Tab comes back to the day it left"
    );
}

#[gpui::test]
fn calendar_keys_cross_between_two_months(cx: &mut TestAppContext) {
    let (cx, _) = mount_calendar(cx, january(31), |c| c.months(2));
    assert_eq!(shown_months(cx), ["January 2026", "February 2026"]);
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    press_settled(cx, "right");
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Sunday, February 1, 2026")
    );
    assert_eq!(shown_months(cx), ["January 2026", "February 2026"]);
    // Past the second month, the months move by one.
    press_settled(cx, "pagedown");
    assert_eq!(focused_button(cx).as_deref(), Some("Sunday, March 1, 2026"));
    assert_eq!(shown_months(cx), ["February 2026", "March 2026"]);
}

#[gpui::test]
fn a_calendar_owner_decides_the_month_it_controls(cx: &mut TestAppContext) {
    let shown = Rc::new(Cell::new(january(1)));
    let asked = Rc::new(RefCell::new(Vec::new()));
    let (cx, _) = mount_calendar(cx, january(31), {
        let (shown, asked) = (shown.clone(), asked.clone());
        move |calendar| {
            let asked = asked.clone();
            calendar
                .focus_date(shown.get())
                .on_focus_date_change(move |date, _, _| asked.borrow_mut().push(*date))
        }
    });
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    press_settled(cx, "right");
    assert_eq!(*asked.borrow(), [Date::constant(2026, 2, 1)]);
    assert_eq!(shown_months(cx), ["January 2026"], "the owner refused");
    let last = "Saturday, January 31, 2026, selected";
    assert_eq!(focused_button(cx).as_deref(), Some(last));

    // Focus that went elsewhere stays there when the month comes later.
    press_settled(cx, "tab");
    shown.set(Date::constant(2026, 2, 1));
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(shown_months(cx), ["February 2026"]);
    assert_eq!(focused_button(cx).as_deref(), Some("After"));
}

#[gpui::test]
fn a_calendar_handle_shows_another_month(cx: &mut TestAppContext) {
    let handle = CalendarHandle::new();
    let (cx, _) = mount_calendar(cx, january(15), {
        let handle = handle.clone();
        move |calendar| calendar.handle(&handle)
    });
    cx.update(|window, cx| handle.navigate_to(Date::constant(2027, 5, 9), window, cx));
    settle(cx);
    assert_eq!(shown_months(cx), ["May 2027"]);
    click_label(cx, "Previous month");
    assert_eq!(shown_months(cx), ["April 2027"]);
}

#[gpui::test]
fn a_right_to_left_calendar_mirrors_its_days_and_arrows(cx: &mut TestAppContext) {
    let (cx, _) = mount_calendar(cx, january(15), |c| c);
    cx.update(|_, cx| gpui_asterism::base::LayoutDirection::Rtl.set_global(cx));
    settle(cx);
    let (sunday, _) = center_of(cx, "Sunday, January 11, 2026");
    let (saturday, _) = center_of(cx, "Saturday, January 17, 2026");
    assert!(sunday > saturday, "{sunday} > {saturday}");
    let (previous, _) = center_of(cx, "Previous month");
    let (next, _) = center_of(cx, "Next month");
    assert!(previous > next, "{previous} > {next}");
    click_label(cx, "Thursday, January 15, 2026, selected");
    press_settled(cx, "left");
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Friday, January 16, 2026")
    );
}

/// What a date field under test holds, and what it reported.
#[derive(Clone, Default)]
struct Due {
    value: Rc<Cell<Option<Date>>>,
    reported: Rc<RefCell<Vec<Option<Date>>>>,
    errors: Rc<RefCell<Vec<Option<&'static str>>>>,
}

/// A date field whose owner keeps what it reports, on January 15, 2026,
/// with a button to its right, out of its calendar's way.
fn mount_date_input(
    cx: &mut TestAppContext,
    value: Option<Date>,
    with: impl Fn(DateInput) -> DateInput + 'static,
) -> (&mut VisualTestContext, Due) {
    let noon = std::time::UNIX_EPOCH + Duration::from_secs(1_768_478_400);
    cx.update(|cx| gpui_asterism::clock::set_now(cx, Some(noon)));
    let due = Due::default();
    due.value.set(value);
    let kept = due.clone();
    let cx = mount_in_root(cx, move || {
        let (due, errors) = (kept.clone(), kept.errors.clone());
        let input = DateInput::new("due", "Due date")
            .width(px(200.0))
            .value(kept.value.get())
            .on_change(move |date, window, _| {
                due.value.set(*date);
                due.reported.borrow_mut().push(*date);
                window.refresh();
            })
            .on_entry_error_change(move |error, _, _| {
                let kind = error.as_ref().map(|error| error.kind());
                errors.borrow_mut().push(kind);
            });
        div()
            .flex()
            .gap(px(60.0))
            .child(with(input))
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    (cx, due)
}

/// The date or time field's text, and whether it has focus. A field with a
/// calendar is a combo box.
fn date_text(cx: &mut VisualTestContext) -> (String, bool) {
    cx.update(|window, _| {
        let mut fields = window.find_all_by_role(Role::ComboBox);
        fields.extend(window.find_all_by_role(Role::TextInput));
        let text = fields.remove(0);
        let value = text.value().unwrap_or_default().to_owned();
        (value, text.focused() == Some(true))
    })
}

fn date_calendar_shown(cx: &mut VisualTestContext) -> bool {
    settle(cx);
    !shown_months(cx).is_empty()
}

fn click_date_text(cx: &mut VisualTestContext) {
    let center = cx.update(|window, _| {
        let text = window.find_all_by_role(Role::ComboBox).remove(0);
        text.bounds().center()
    });
    click(cx, center.x.into(), center.y.into());
    settle(cx);
}

fn type_date(cx: &mut VisualTestContext, text: &str) {
    for character in text.chars() {
        cx.simulate_input(&character.to_string());
        settle(cx);
    }
}

#[gpui::test]
fn a_date_input_opens_by_keyboard_and_keeps_focus_in_its_text(cx: &mut TestAppContext) {
    for open in ["down", "alt-down"] {
        let (cx, due) = mount_date_input(cx, Some(january(6)), |input| input);
        press_settled(cx, "tab");
        assert_eq!(focused_button(cx).as_deref(), Some("Open calendar"));
        press_settled(cx, "tab");
        assert_eq!(date_text(cx), ("January 6, 2026".to_owned(), true));
        assert!(!date_calendar_shown(cx));
        press_settled(cx, "end");
        press_settled(cx, "backspace");
        press_settled(cx, open);
        assert!(date_calendar_shown(cx), "{open}");
        assert!(date_text(cx).1, "{open}");
        // Escape closes the calendar and leaves the draft alone.
        press_settled(cx, "escape");
        assert!(!date_calendar_shown(cx), "{open}");
        assert_eq!(date_text(cx), ("January 6, 202".to_owned(), true));
        assert!(due.reported.borrow().is_empty());
    }
}

#[gpui::test]
fn a_date_input_button_moves_focus_into_its_calendar(cx: &mut TestAppContext) {
    let (cx, _) = mount_date_input(cx, Some(january(6)), |input| input);
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert!(date_calendar_shown(cx));
    assert_eq!(focused_button(cx).as_deref(), Some("Previous month"));
    let named = |cx: &mut VisualTestContext| {
        let nodes = accessibility_nodes(cx);
        nodes.iter().any(|(name, _)| name == "Choose date")
    };
    assert!(named(cx), "the calendar's dialog is named");
    press_settled(cx, "escape");
    assert!(!date_calendar_shown(cx));
    assert!(!named(cx));
    assert!(date_text(cx).1, "focus left on nothing goes to the text");
}

#[gpui::test]
fn a_date_field_that_opened_its_calendar_is_let_go(cx: &mut TestAppContext) {
    // What its handler holds shows whether anything still holds the handler.
    for with_time in [false, true] {
        let held = Rc::new(());
        let shown = Rc::new(Cell::new(true));
        let cx = mount_in_root(cx, {
            let (held, shown) = (held.clone(), shown.clone());
            move || {
                let held = held.clone();
                match (shown.get(), with_time) {
                    (false, _) => div().into_any_element(),
                    (true, false) => DateInput::new("due", "Due date")
                        .on_change(move |_, _, _| drop(held.clone()))
                        .into_any_element(),
                    (true, true) => DateTimeInput::new("due", "Due date")
                        .on_change(move |_, _, _| drop(held.clone()))
                        .into_any_element(),
                }
            }
        });
        assert!(Rc::strong_count(&held) > 2, "the field holds it");
        click_label(cx, "Open calendar");
        assert!(date_calendar_shown(cx));
        shown.set(false);
        for _ in 0..3 {
            cx.update(|window, _| window.refresh());
            settle(cx);
        }
        assert_eq!(Rc::strong_count(&held), 2, "with a time: {with_time}");
    }
}

#[gpui::test]
fn tab_reaches_a_date_inputs_open_calendar_from_its_text(cx: &mut TestAppContext) {
    let (cx, _) = mount_date_input(cx, Some(january(6)), |input| input);
    click_date_text(cx);
    press_settled(cx, "tab");
    assert!(date_calendar_shown(cx));
    assert_eq!(focused_button(cx).as_deref(), Some("Previous month"));
}

#[gpui::test]
fn a_press_outside_closes_a_date_input_calendar(cx: &mut TestAppContext) {
    let (cx, _) = mount_date_input(cx, Some(january(6)), |input| input);
    click_date_text(cx);
    assert!(date_calendar_shown(cx));
    assert!(date_text(cx).1);
    // A press in the text is not outside.
    click_date_text(cx);
    assert!(date_calendar_shown(cx));
    let (x, y) = center_of(cx, "After");
    click(cx, x, y);
    assert!(!date_calendar_shown(cx));
    assert!(!date_text(cx).1, "focus stays where the press put it");
    // The toggle closes what it opened.
    click_label(cx, "Open calendar");
    assert!(date_calendar_shown(cx));
    let toggle = cx.update(|window, _| {
        let buttons = window.find_all_by_label("Close calendar");
        let toggle = buttons.iter().min_by(|a, b| {
            let top =
                |button: &&_| f32::from(gpui_asterism::test::ElementSnapshot::bounds(button).top());
            top(a).total_cmp(&top(b))
        });
        toggle.unwrap().bounds().center()
    });
    click(cx, toggle.x.into(), toggle.y.into());
    assert!(!date_calendar_shown(cx));
}

#[gpui::test]
fn picking_a_day_commits_it_and_closes_the_calendar(cx: &mut TestAppContext) {
    let (cx, due) = mount_date_input(cx, Some(january(6)), |input| input);
    click_date_text(cx);
    press_settled(cx, "end");
    type_date(cx, "x");
    click_label(cx, "Tuesday, January 20, 2026");
    assert!(!date_calendar_shown(cx));
    assert_eq!(*due.reported.borrow(), [Some(january(20))]);
    assert_eq!(date_text(cx), ("January 20, 2026".to_owned(), true));
}

#[gpui::test]
fn a_typed_date_reports_once_and_moves_the_open_calendar(cx: &mut TestAppContext) {
    let (cx, due) = mount_date_input(cx, None, |input| input);
    click_date_text(cx);
    assert_eq!(shown_months(cx), ["January 2026"]);
    type_date(cx, "3/5/2026");
    let march = Date::constant(2026, 3, 5);
    assert_eq!(*due.reported.borrow(), [Some(march)]);
    assert_eq!(shown_months(cx), ["March 2026"]);
    assert_eq!(date_text(cx).0, "3/5/2026", "the text stays as typed");
    press_settled(cx, "enter");
    assert_eq!(date_text(cx).0, "March 5, 2026");
    assert_eq!(due.value.get(), Some(march));
    assert!(due.errors.borrow().is_empty());
}

#[gpui::test]
fn a_date_input_rejects_what_it_cannot_take(cx: &mut TestAppContext) {
    // Text that is no date waits for a commit.
    let (cx, due) = mount_date_input(cx, Some(january(6)), |input| input.max(january(31)));
    click_date_text(cx);
    press_settled(cx, "escape");
    press_settled(cx, "secondary-a");
    type_date(cx, "xy");
    assert!(due.errors.borrow().is_empty());
    press_settled(cx, "enter");
    assert_eq!(*due.errors.borrow(), [Some("unreadable")]);
    assert_eq!(date_text(cx).0, "xy");
    // A complete date past the last one is refused as it is typed.
    press_settled(cx, "secondary-a");
    type_date(cx, "2/3/2026");
    assert_eq!(due.errors.borrow().last(), Some(&Some("outOfRange")));
    assert!(due.reported.borrow().is_empty());
    // A value from outside replaces the text and ends the rejection.
    due.value.set(Some(january(9)));
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(date_text(cx).0, "January 9, 2026");
    assert_eq!(due.errors.borrow().last(), Some(&None));
}

#[gpui::test]
fn leaving_a_date_input_commits_its_text(cx: &mut TestAppContext) {
    let (cx, due) = mount_date_input(cx, Some(january(6)), |input| input);
    click_date_text(cx);
    press_settled(cx, "escape");
    press_settled(cx, "secondary-a");
    press_settled(cx, "backspace");
    let (x, y) = center_of(cx, "After");
    click(cx, x, y);
    settle(cx);
    assert_eq!(*due.reported.borrow(), [None]);
}

#[gpui::test]
fn a_form_says_when_its_date_inputs_reject_a_date(cx: &mut TestAppContext) {
    let errors = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let errors = errors.clone();
        move || {
            let errors = errors.clone();
            FormLayout::new("form")
                .default_entry_error_behavior(EntryErrorBehavior::BlurOrEnter)
                .child(DateInput::new("due", "Due date").on_entry_error_change(
                    move |error, _, _| {
                        errors.borrow_mut().push(error.as_ref().map(|e| e.kind()));
                    },
                ))
                .into_any_element()
        }
    });
    activate(cx);
    click_date_text(cx);
    type_date(cx, "2/30/2026");
    assert!(errors.borrow().is_empty());
    press_settled(cx, "enter");
    assert_eq!(*errors.borrow(), [Some("nonexistent")]);
}

#[gpui::test]
fn a_locked_date_input_keeps_its_tab_stops_and_its_date(cx: &mut TestAppContext) {
    for disabled in [true, false] {
        let (cx, due) = mount_date_input(cx, Some(january(6)), move |input| {
            input.has_clear(true).disabled(disabled).loading(!disabled)
        });
        press_settled(cx, "tab");
        assert_eq!(focused_button(cx).as_deref(), Some("Open calendar"));
        press_settled(cx, "enter");
        assert!(!date_calendar_shown(cx), "disabled: {disabled}");
        press_settled(cx, "tab");
        assert!(date_text(cx).1, "disabled: {disabled}");
        press_settled(cx, "down");
        type_date(cx, "x");
        press_settled(cx, "backspace");
        press_settled(cx, "enter");
        click_date_text(cx);
        assert!(!date_calendar_shown(cx), "disabled: {disabled}");
        assert_eq!(date_text(cx).0, "January 6, 2026");
        assert!(due.reported.borrow().is_empty());
        let clear = cx.update(|window, _| window.try_find_by_label("Clear Due date").is_some());
        assert!(!clear, "disabled: {disabled}");
    }
}

#[gpui::test]
fn clearing_a_date_input_reports_none_and_focuses_it(cx: &mut TestAppContext) {
    let (cx, due) = mount_date_input(cx, Some(january(6)), |input| input.has_clear(true));
    click_label(cx, "Clear Due date");
    assert_eq!(*due.reported.borrow(), [None]);
    assert_eq!(date_text(cx), (String::new(), true));
}

/// What a time field under test holds, and what it reported.
#[derive(Clone, Default)]
struct Start {
    value: Rc<Cell<Option<Time>>>,
    reported: Rc<RefCell<Vec<Option<Time>>>>,
    errors: Rc<RefCell<Vec<Option<&'static str>>>>,
}

fn at(hour: i8, minute: i8) -> Time {
    Time::constant(hour, minute, 0, 0)
}

/// A time field whose owner keeps what it reports, before a button.
fn mount_time_input(
    cx: &mut TestAppContext,
    value: Option<Time>,
    with: impl Fn(TimeInput) -> TimeInput + 'static,
) -> (&mut VisualTestContext, Start) {
    let start = Start::default();
    start.value.set(value);
    let kept = start.clone();
    let cx = mount_in_root(cx, move || {
        let (start, errors) = (kept.clone(), kept.errors.clone());
        let input = TimeInput::new("start", "Start")
            .width(px(200.0))
            .value(kept.value.get())
            .on_change(move |time, window, _| {
                start.value.set(*time);
                start.reported.borrow_mut().push(*time);
                window.refresh();
            })
            .on_entry_error_change(move |error, _, _| {
                let kind = error.as_ref().map(|error| error.kind());
                errors.borrow_mut().push(kind);
            });
        div()
            .flex()
            .gap(px(20.0))
            .child(with(input))
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    (cx, start)
}

#[gpui::test]
fn a_typed_time_reports_as_it_is_read_and_is_rewritten_on_blur(cx: &mut TestAppContext) {
    let (cx, start) = mount_time_input(cx, None, |input| input);
    press_settled(cx, "tab");
    type_date(cx, "2:30 pm");
    // "2" is two in the morning until more is typed.
    assert_eq!(start.reported.borrow().first(), Some(&Some(at(2, 0))));
    assert_eq!(start.reported.borrow().last(), Some(&Some(at(14, 30))));
    press_settled(cx, "enter");
    assert_eq!(date_text(cx), ("2:30 pm".to_owned(), true));
    press_settled(cx, "tab");
    assert_eq!(date_text(cx), ("2:30 PM".to_owned(), false));
    assert_eq!(start.value.get(), Some(at(14, 30)));
    assert!(start.errors.borrow().is_empty());
}

#[gpui::test]
fn arrow_keys_step_a_time_around_midnight(cx: &mut TestAppContext) {
    let (cx, start) = mount_time_input(cx, Some(at(23, 50)), |input| input.increment(15));
    press_settled(cx, "tab");
    // A draft that is no time gives way to the step.
    press_settled(cx, "secondary-a");
    type_date(cx, "x");
    press_settled(cx, "up");
    assert_eq!(date_text(cx), ("12:05 AM".to_owned(), true));
    assert!(announces(cx, "12:05 AM"));
    press_settled(cx, "down");
    assert_eq!(date_text(cx).0, "11:50 PM");
    assert_eq!(*start.reported.borrow(), [Some(at(0, 5)), Some(at(23, 50))]);
    press_settled(cx, "tab");
    assert!(!announces(cx, "11:50 PM"));
    assert_eq!(start.reported.borrow().len(), 2);
}

#[gpui::test]
fn a_step_keeps_to_a_time_inputs_bounds(cx: &mut TestAppContext) {
    let (cx, start) = mount_time_input(cx, Some(at(16, 50)), |input| {
        input.min(at(9, 0)).max(at(17, 0)).increment(15)
    });
    press_settled(cx, "tab");
    press_settled(cx, "up");
    assert!(start.reported.borrow().is_empty());
    press_settled(cx, "down");
    assert_eq!(*start.reported.borrow(), [Some(at(16, 35))]);
}

#[gpui::test]
fn an_empty_time_input_steps_from_the_time_it_is(cx: &mut TestAppContext) {
    let now = std::time::UNIX_EPOCH + Duration::from_secs(1_768_478_435);
    let (cx, start) = mount_time_input(cx, None, |input| input);
    cx.update(|_, cx| gpui_asterism::clock::set_now(cx, Some(now)));
    press_settled(cx, "tab");
    press_settled(cx, "up");
    let wall = jiff::Timestamp::try_from(now)
        .unwrap()
        .to_zoned_datetime(jiff::tz::TimeZone::system());
    let next = i32::from(wall.hour()) * 60 + i32::from(wall.minute()) + 1;
    let expected = at((next / 60 % 24) as i8, (next % 60) as i8);
    assert_eq!(*start.reported.borrow(), [Some(expected)]);
}

#[gpui::test]
fn a_time_input_rejects_what_it_cannot_take(cx: &mut TestAppContext) {
    let (cx, start) = mount_time_input(cx, Some(at(10, 0)), |input| input.max(at(17, 0)));
    press_settled(cx, "tab");
    press_settled(cx, "secondary-a");
    type_date(cx, "xy");
    assert!(start.errors.borrow().is_empty());
    press_settled(cx, "enter");
    assert_eq!(*start.errors.borrow(), [Some("unreadable")]);
    // Whole, it is refused as it is typed.
    press_settled(cx, "secondary-a");
    type_date(cx, "18:30");
    assert_eq!(start.errors.borrow().last(), Some(&Some("outOfRange")));
    press_settled(cx, "tab");
    assert_eq!(date_text(cx), ("18:30".to_owned(), false));
    assert_ne!(start.value.get(), Some(at(18, 30)));
    // A value from outside replaces the text and ends the rejection.
    start.value.set(Some(at(11, 15)));
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(date_text(cx).0, "11:15 AM");
    assert_eq!(start.errors.borrow().last(), Some(&None));
}

#[gpui::test]
fn a_time_input_takes_edits_while_loading_and_none_while_disabled(cx: &mut TestAppContext) {
    for disabled in [true, false] {
        let (cx, start) = mount_time_input(cx, Some(at(10, 0)), move |input| {
            input.has_clear(true).disabled(disabled).loading(!disabled)
        });
        press_settled(cx, "tab");
        assert!(date_text(cx).1, "disabled: {disabled}");
        press_settled(cx, "up");
        press_settled(cx, "secondary-a");
        type_date(cx, "3 pm");
        press_settled(cx, "enter");
        let clear = cx.update(|window, _| window.try_find_by_label("Clear Start").is_some());
        assert_eq!(clear, !disabled);
        if disabled {
            assert_eq!(date_text(cx).0, "10:00 AM");
            assert!(start.reported.borrow().is_empty());
        } else {
            assert_eq!(start.reported.borrow().first(), Some(&Some(at(10, 1))));
            assert_eq!(start.value.get(), Some(at(15, 0)));
        }
    }
}

#[gpui::test]
fn emptying_a_time_input_reports_none(cx: &mut TestAppContext) {
    let (cx, start) = mount_time_input(cx, Some(at(10, 0)), |input| input.has_clear(true));
    click_label(cx, "Clear Start");
    assert_eq!(*start.reported.borrow(), [None]);
    assert_eq!(date_text(cx), (String::new(), true));
    // By hand, it reports once the field commits.
    start.value.set(Some(at(10, 0)));
    cx.update(|window, _| window.refresh());
    settle(cx);
    press_settled(cx, "secondary-a");
    press_settled(cx, "backspace");
    assert_eq!(start.reported.borrow().len(), 1);
    press_settled(cx, "tab");
    assert_eq!(*start.reported.borrow(), [None, None]);
}

/// What a date and time field under test holds, what it reported, and its
/// bounds.
#[derive(Clone, Default)]
struct Meeting {
    value: Rc<Cell<Option<DateTime>>>,
    max: Rc<Cell<Option<DateTime>>>,
    reported: Rc<RefCell<Vec<Option<DateTime>>>>,
    errors: Rc<RefCell<Vec<Option<&'static str>>>>,
}

fn meeting(day: i8, hour: i8, minute: i8) -> DateTime {
    january(day).to_datetime(at(hour, minute))
}

/// A date and time field whose owner keeps what it reports, on January 15,
/// 2026, with a button to its right.
fn mount_date_time_input(
    cx: &mut TestAppContext,
    value: Option<DateTime>,
    with: impl Fn(DateTimeInput) -> DateTimeInput + 'static,
) -> (&mut VisualTestContext, Meeting) {
    let noon = std::time::UNIX_EPOCH + Duration::from_secs(1_768_478_400);
    cx.update(|cx| gpui_asterism::clock::set_now(cx, Some(noon)));
    let meeting = Meeting::default();
    meeting.value.set(value);
    let kept = meeting.clone();
    let cx = mount_in_root(cx, move || {
        let (meeting, errors) = (kept.clone(), kept.errors.clone());
        let input = DateTimeInput::new("meeting", "Meeting")
            .width(px(420.0))
            .value(kept.value.get())
            .max(kept.max.get())
            .on_change(move |value, window, _| {
                meeting.value.set(*value);
                meeting.reported.borrow_mut().push(*value);
                window.refresh();
            })
            .on_entry_error_change(move |error, _, _| {
                let kind = error.as_ref().map(|error| error.kind());
                errors.borrow_mut().push(kind);
            });
        div()
            .flex()
            .gap(px(60.0))
            .child(with(input))
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    (cx, meeting)
}

/// The time's text beside a date, and whether it has focus.
fn meeting_time(cx: &mut VisualTestContext) -> (String, bool) {
    cx.update(|window, _| {
        let text = window.find_by_label("Meeting time");
        let value = text.value().unwrap_or_default().to_owned();
        (value, text.focused() == Some(true))
    })
}

/// The times listed under the field, and the one of them that is selected.
fn listed_times(cx: &mut VisualTestContext) -> (Vec<String>, Option<String>) {
    settle(cx);
    let nodes = accessibility_tree(cx);
    let list = nodes.as_object().unwrap().values().find(|node| {
        node["aria"]["role"] == "ListBox" && node["aria"]["label"] == "Meeting time options"
    });
    let Some(list) = list else {
        return (Vec::new(), None);
    };
    let options = list["children"].as_array().unwrap().iter();
    let options: Vec<_> = options
        .map(|id| &nodes[id.as_str().unwrap()]["aria"])
        .collect();
    let name = |option: &serde_json::Value| option["label"].as_str().unwrap().to_owned();
    let selected = options.iter().find(|option| option["selected"] == true);
    let selected = selected.map(|option| name(option));
    (
        options.iter().map(|option| name(option)).collect(),
        selected,
    )
}

/// Whether a live region says `text`. A row of the list named so does not
/// count.
fn says(cx: &mut VisualTestContext, text: &str) -> bool {
    announced(cx).iter().any(|(said, _)| said == text)
}

/// Presses the listed time `row` rows from the top: the list lies flush
/// under the field, 4px around 32px rows.
fn click_listed_time(cx: &mut VisualTestContext, row: f32) {
    let time = cx.update(|window, _| window.find_by_label("Meeting time").bounds());
    let (x, y) = (f32::from(time.left()), f32::from(time.center().y));
    click(cx, x, y + 16.0 + 4.0 + 32.0 * row + 16.0);
    settle(cx);
}

/// Moves focus to the time with the keyboard, which opens nothing.
fn tab_to_time(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        press_settled(cx, "tab");
    }
    assert!(meeting_time(cx).1);
}

#[gpui::test]
fn a_new_date_keeps_the_time_within_its_days_bounds(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 18, 30)), |input| {
        input.min(meeting(5, 9, 0))
    });
    held.max.set(Some(meeting(20, 17, 0)));
    cx.update(|window, _| window.refresh());
    settle(cx);
    click_label(cx, "Open calendar");
    assert!(date_calendar_shown(cx));
    click_label(cx, "Monday, January 19, 2026");
    assert!(!date_calendar_shown(cx));
    assert_eq!(*held.reported.borrow(), [Some(meeting(19, 18, 30))]);
    assert_eq!(date_text(cx), ("January 19, 2026".to_owned(), true));
    // The last day ends at 5 PM.
    press_settled(cx, "secondary-a");
    type_date(cx, "1/20/2026");
    assert_eq!(held.value.get(), Some(meeting(20, 17, 0)));
    assert_eq!(meeting_time(cx).0, "5:00 PM");
}

#[gpui::test]
fn a_first_date_takes_the_time_it_is(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, None, |input| input);
    let wall = jiff::Timestamp::from_second(1_768_478_400)
        .unwrap()
        .to_zoned_datetime(jiff::tz::TimeZone::system());
    click_label(cx, "Open calendar");
    click_label(cx, "Tuesday, January 20, 2026");
    let expected = january(20).to_datetime(at(wall.hour(), wall.minute()));
    assert_eq!(*held.reported.borrow(), [Some(expected)]);
}

#[gpui::test]
fn emptying_the_date_reports_none_and_emptying_the_time_nothing(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 14, 30)), |input| input);
    tab_to_time(cx);
    press_settled(cx, "secondary-a");
    press_settled(cx, "backspace");
    press_settled(cx, "tab");
    assert!(held.reported.borrow().is_empty());
    assert_eq!(meeting_time(cx), ("2:30 PM".to_owned(), false));
    press_settled(cx, "shift-tab");
    press_settled(cx, "shift-tab");
    assert!(date_text(cx).1);
    press_settled(cx, "secondary-a");
    press_settled(cx, "backspace");
    press_settled(cx, "tab");
    assert_eq!(*held.reported.borrow(), [None]);
    assert_eq!(meeting_time(cx).0, "");
}

#[gpui::test]
fn a_time_is_typed_and_stepped_on_its_date(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 14, 30)), |input| {
        input.time_increment(15).min(meeting(6, 14, 0))
    });
    tab_to_time(cx);
    press_settled(cx, "up");
    assert_eq!(held.value.get(), Some(meeting(6, 14, 45)));
    assert!(says(cx, "2:45 PM"));
    for _ in 0..5 {
        press_settled(cx, "down");
    }
    assert_eq!(held.value.get(), Some(meeting(6, 14, 0)), "the first time");
    press_settled(cx, "secondary-a");
    type_date(cx, "4:07 pm");
    assert_eq!(held.value.get(), Some(meeting(6, 16, 7)));
    press_settled(cx, "tab");
    assert_eq!(meeting_time(cx), ("4:07 PM".to_owned(), false));
    // The bound holds on its own day alone.
    held.value.set(Some(meeting(7, 14, 0)));
    cx.update(|window, _| window.refresh());
    settle(cx);
    press_settled(cx, "shift-tab");
    press_settled(cx, "down");
    assert_eq!(held.value.get(), Some(meeting(7, 13, 45)));
}

#[gpui::test]
fn a_time_without_a_date_is_not_reported(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, None, |input| input.time_option_interval(60));
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    assert!(meeting_time(cx).1);
    press_settled(cx, "up");
    type_date(cx, "3 pm");
    press_settled(cx, "enter");
    press_settled(cx, "alt-down");
    assert_eq!(listed_times(cx).0.len(), 24);
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert!(listed_times(cx).0.is_empty());
    assert_eq!(meeting_time(cx).0, "");
    assert!(held.reported.borrow().is_empty());
}

#[gpui::test]
fn a_rejected_date_comes_before_a_rejected_time(cx: &mut TestAppContext) {
    const TIME: &str = "Invalid time";
    let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 14, 30)), |input| input);
    tab_to_time(cx);
    press_settled(cx, "secondary-a");
    type_date(cx, "xy");
    press_settled(cx, "enter");
    assert!(held.errors.borrow().is_empty(), "times are not reported");
    assert_eq!(meeting_time(cx).0, "xy");
    let count = |cx: &mut VisualTestContext| {
        let said = announced(cx);
        said.iter()
            .filter(|(text, now)| text == TIME && *now)
            .count()
    };
    assert_eq!(count(cx), 1, "with the message under the field");
    press_settled(cx, "shift-tab");
    press_settled(cx, "secondary-a");
    type_date(cx, "zz");
    press_settled(cx, "enter");
    assert_eq!(*held.errors.borrow(), [Some("unreadable")]);
    assert_eq!(date_text(cx).0, "zz");
    assert_eq!(count(cx), 1, "though the date's message took its place");
    assert!(held.reported.borrow().is_empty());
    // A value from outside ends both.
    held.value.set(Some(meeting(9, 9, 0)));
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(held.errors.borrow().last(), Some(&None));
    assert_eq!(date_text(cx).0, "January 9, 2026");
    assert_eq!(meeting_time(cx).0, "9:00 AM");
    assert_eq!(count(cx), 0);
}

#[gpui::test]
fn a_locked_date_time_input_keeps_its_tab_stops_and_its_value(cx: &mut TestAppContext) {
    for disabled in [true, false] {
        let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 14, 30)), move |input| {
            input
                .has_clear(true)
                .time_option_interval(30)
                .disabled(disabled)
                .loading(!disabled)
        });
        press_settled(cx, "tab");
        assert_eq!(focused_button(cx).as_deref(), Some("Open calendar"));
        press_settled(cx, "enter");
        press_settled(cx, "tab");
        assert!(date_text(cx).1, "disabled: {disabled}");
        press_settled(cx, "down");
        type_date(cx, "x");
        assert!(!date_calendar_shown(cx), "disabled: {disabled}");
        press_settled(cx, "tab");
        assert!(meeting_time(cx).1, "disabled: {disabled}");
        for key in ["up", "down", "alt-down", "backspace", "enter"] {
            press_settled(cx, key);
        }
        type_date(cx, "x");
        let (x, y) = center_of(cx, "Meeting time");
        click(cx, x, y);
        assert!(listed_times(cx).0.is_empty(), "disabled: {disabled}");
        assert_eq!(date_text(cx).0, "January 6, 2026");
        assert_eq!(meeting_time(cx).0, "2:30 PM");
        assert!(held.reported.borrow().is_empty());
        let clear = cx.update(|window, _| window.try_find_by_label("Clear Meeting").is_some());
        assert!(!clear, "disabled: {disabled}");
    }
}

#[gpui::test]
fn clearing_a_date_time_input_reports_none_and_focuses_the_date(cx: &mut TestAppContext) {
    let (cx, held) =
        mount_date_time_input(cx, Some(meeting(6, 14, 30)), |input| input.has_clear(true));
    click_label(cx, "Clear Meeting");
    assert_eq!(*held.reported.borrow(), [None]);
    assert_eq!(date_text(cx), (String::new(), true));
    assert_eq!(meeting_time(cx), (String::new(), false));
}

#[gpui::test]
fn preset_times_are_picked_with_focus_in_the_text(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 14, 30)), |input| {
        input.time_option_interval(60)
    });
    tab_to_time(cx);
    assert!(listed_times(cx).0.is_empty(), "focus alone opens nothing");
    press_settled(cx, "alt-down");
    let (times, selected) = listed_times(cx);
    assert_eq!(times.len(), 24);
    assert_eq!(
        (times[0].as_str(), times[23].as_str()),
        ("12:00 AM", "11:00 PM")
    );
    assert_eq!(selected, None, "2:30 is between two of them");
    assert!(meeting_time(cx).1);
    assert!(says(cx, "2:00 PM"), "the last one before the time");
    press_settled(cx, "down");
    assert!(says(cx, "3:00 PM") && !says(cx, "2:00 PM"));
    assert!(held.reported.borrow().is_empty(), "the time is not stepped");
    press_settled(cx, "enter");
    assert_eq!(*held.reported.borrow(), [Some(meeting(6, 15, 0))]);
    assert!(listed_times(cx).0.is_empty());
    assert_eq!(meeting_time(cx), ("3:00 PM".to_owned(), true));
    // The ends hold the highlight.
    press_settled(cx, "alt-down");
    assert_eq!(listed_times(cx).1.as_deref(), Some("3:00 PM"));
    press_settled(cx, "end");
    press_settled(cx, "down");
    assert!(says(cx, "11:00 PM"));
    press_settled(cx, "home");
    press_settled(cx, "up");
    assert!(says(cx, "12:00 AM"));
    press_settled(cx, "escape");
    assert!(listed_times(cx).0.is_empty());
    assert_eq!(meeting_time(cx), ("3:00 PM".to_owned(), true));
    assert_eq!(held.reported.borrow().len(), 1);
}

#[gpui::test]
fn a_time_typed_over_the_list_wins_until_a_key_moves_the_highlight(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 9, 0)), |input| {
        input.time_option_interval(60)
    });
    tab_to_time(cx);
    press_settled(cx, "alt-down");
    press_settled(cx, "secondary-a");
    type_date(cx, "1:07 pm");
    assert_eq!(listed_times(cx).0.len(), 24, "typing filters nothing");
    press_settled(cx, "enter");
    assert_eq!(held.value.get(), Some(meeting(6, 13, 7)));
    assert!(listed_times(cx).0.is_empty());
    press_settled(cx, "alt-down");
    press_settled(cx, "secondary-a");
    type_date(cx, "4:20 pm");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(held.value.get(), Some(meeting(6, 17, 0)));
}

#[gpui::test]
fn a_press_picks_a_preset_time_and_one_outside_closes_the_list(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 9, 0)), |input| {
        input
            .min(meeting(6, 9, 0))
            .max(meeting(6, 12, 0))
            .time_option_interval(60)
    });
    click_label(cx, "Meeting time");
    assert_eq!(
        listed_times(cx),
        (
            ["9:00 AM", "10:00 AM", "11:00 AM", "12:00 PM"]
                .map(str::to_owned)
                .to_vec(),
            Some("9:00 AM".to_owned())
        )
    );
    assert!(meeting_time(cx).1);
    // Text no time can be read from gives way to the press.
    press_settled(cx, "secondary-a");
    type_date(cx, "x");
    click_listed_time(cx, 2.0);
    assert_eq!(*held.reported.borrow(), [Some(meeting(6, 11, 0))]);
    assert_eq!(meeting_time(cx), ("11:00 AM".to_owned(), true));
    assert!(listed_times(cx).0.is_empty());

    click_label(cx, "Meeting time");
    click_label(cx, "Meeting time");
    assert_eq!(listed_times(cx).0.len(), 4, "the field is not outside");
    let (x, y) = center_of(cx, "After");
    click(cx, x, y);
    assert!(listed_times(cx).0.is_empty());
    assert!(!meeting_time(cx).1);

    click_label(cx, "Meeting time");
    press_settled(cx, "tab");
    assert!(listed_times(cx).0.is_empty(), "Tab leaves the list");
    assert_eq!(held.reported.borrow().len(), 1);
}

#[gpui::test]
fn an_open_list_of_times_follows_bounds_that_change(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 12, 30)), |input| {
        input.min(meeting(6, 9, 30)).time_option_interval(60)
    });
    tab_to_time(cx);
    press_settled(cx, "alt-down");
    press_settled(cx, "end");
    assert_eq!(listed_times(cx).0.len(), 14);
    held.max.set(Some(meeting(6, 12, 45)));
    cx.update(|window, _| window.refresh());
    assert_eq!(listed_times(cx).0, ["10:00 AM", "11:00 AM", "12:00 PM"]);
    press_settled(cx, "up");
    press_settled(cx, "enter");
    assert_eq!(held.value.get(), Some(meeting(6, 11, 0)));
    // Bounds no preset time fits in leave no list.
    press_settled(cx, "alt-down");
    assert_eq!(listed_times(cx).0.len(), 3);
    held.max.set(Some(meeting(6, 9, 45)));
    cx.update(|window, _| window.refresh());
    assert!(listed_times(cx).0.is_empty());
    press_settled(cx, "alt-down");
    assert!(listed_times(cx).0.is_empty());
}

/// What a date range field under test holds, and what it reported.
#[derive(Clone, Default)]
struct Nights {
    value: Rc<Cell<Option<DateRange>>>,
    reported: Rc<RefCell<Vec<Option<DateRange>>>>,
}

/// A date range field of one month whose owner keeps what it reports, on
/// January 15, 2026, with a button to its right, out of its calendar's way.
fn mount_date_range_input(
    cx: &mut TestAppContext,
    value: Option<DateRange>,
    with: impl Fn(DateRangeInput) -> DateRangeInput + 'static,
) -> (&mut VisualTestContext, Nights) {
    let noon = std::time::UNIX_EPOCH + Duration::from_secs(1_768_478_400);
    cx.update(|cx| gpui_asterism::clock::set_now(cx, Some(noon)));
    let nights = Nights::default();
    nights.value.set(value);
    let kept = nights.clone();
    let cx = mount_in_root(cx, move || {
        let nights = kept.clone();
        let input = DateRangeInput::new("stay", "Stay")
            .width(px(240.0))
            .months(1)
            .value(kept.value.get())
            .on_change(move |range, window, _| {
                nights.value.set(*range);
                nights.reported.borrow_mut().push(*range);
                window.refresh();
            });
        div()
            .flex()
            .gap(px(260.0))
            .child(with(input))
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    (cx, nights)
}

const EMPTY_STAY: &str = "Stay: Select date range";

#[gpui::test]
fn a_date_range_input_reports_a_range_once_both_ends_are_picked(cx: &mut TestAppContext) {
    let (cx, nights) = mount_date_range_input(cx, None, |input| input);
    click_label(cx, EMPTY_STAY);
    assert!(date_calendar_shown(cx));
    click_label(cx, "Tuesday, January 20, 2026");
    assert!(nights.reported.borrow().is_empty(), "only a first day");
    assert!(date_calendar_shown(cx));
    click_label(cx, "Tuesday, January 13, 2026");
    let range = DateRange::new(january(13), january(20));
    assert_eq!(*nights.reported.borrow(), [Some(range)]);
    assert!(!date_calendar_shown(cx));
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Stay: Jan 13 – Jan 20"),
        "focus goes back to the field"
    );
}

#[gpui::test]
fn a_date_range_input_opens_and_closes_by_keyboard(cx: &mut TestAppContext) {
    for open in ["enter", "space"] {
        let (cx, nights) = mount_date_range_input(cx, None, |input| input);
        // The calendar icon does what the field does, and is no Tab stop.
        press_settled(cx, "tab");
        assert_eq!(focused_button(cx).as_deref(), Some(EMPTY_STAY));
        press_settled(cx, open);
        assert!(date_calendar_shown(cx), "{open}");
        assert_eq!(focused_button(cx).as_deref(), Some("Previous month"));
        press_settled(cx, "escape");
        assert!(!date_calendar_shown(cx), "{open}");
        assert_eq!(focused_button(cx).as_deref(), Some(EMPTY_STAY));
        assert!(nights.reported.borrow().is_empty());
    }
}

#[gpui::test]
fn a_press_outside_closes_a_date_range_input_calendar(cx: &mut TestAppContext) {
    let (cx, nights) = mount_date_range_input(cx, None, |input| input);
    click_label(cx, "Open calendar");
    assert!(date_calendar_shown(cx));
    // The first day picked goes with the calendar.
    click_label(cx, "Tuesday, January 20, 2026");
    click_label(cx, "After");
    assert!(!date_calendar_shown(cx));
    assert!(nights.reported.borrow().is_empty());
    click_label(cx, EMPTY_STAY);
    click_label(cx, "Tuesday, January 13, 2026");
    assert!(nights.reported.borrow().is_empty(), "a first day again");
    // The field closes what it opened.
    click_label(cx, EMPTY_STAY);
    assert!(!date_calendar_shown(cx));
}

#[gpui::test]
fn a_date_range_input_keeps_to_its_constraints(cx: &mut TestAppContext) {
    let (cx, nights) = mount_date_range_input(cx, None, |input| {
        input
            .min(january(5))
            .min_range_span(3)
            .max_range_span(5)
            .date_constraint(|date| date.weekday() != Weekday::Sunday)
    });
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Next month"),
        "no month before the first date, so focus passes its button"
    );
    for refused in ["Friday, January 2, 2026", "Sunday, January 11, 2026"] {
        click_label(cx, refused);
    }
    click_label(cx, "Tuesday, January 13, 2026");
    click_label(cx, "Wednesday, January 14, 2026");
    click_label(cx, "Monday, January 19, 2026");
    assert!(nights.reported.borrow().is_empty());
    click_label(cx, "Saturday, January 17, 2026");
    let range = DateRange::new(january(13), january(17));
    assert_eq!(*nights.reported.borrow(), [Some(range)]);
}

#[gpui::test]
fn a_date_range_preset_commits_and_closes(cx: &mut TestAppContext) {
    let week = DateRange::new(january(5), january(11));
    let (cx, nights) = mount_date_range_input(cx, None, move |input| {
        input.max_range_span(14).presets([
            DateRangePreset::new("Whole month", DateRange::new(january(1), january(31))),
            DateRangePreset::new("Second week", week),
        ])
    });
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Second week"),
        "focus passes a preset that is disabled"
    );
    click_label(cx, "Whole month");
    assert!(date_calendar_shown(cx), "too long");
    // The press left focus on it, and a key does no more there.
    assert_eq!(focused_button(cx).as_deref(), Some("Whole month"));
    press_settled(cx, "enter");
    assert!(nights.reported.borrow().is_empty());
    click_label(cx, "Second week");
    assert!(!date_calendar_shown(cx));
    assert_eq!(*nights.reported.borrow(), [Some(week)]);
    assert_eq!(focused_button(cx).as_deref(), Some("Stay: Jan 5 – Jan 11"));
}

#[gpui::test]
fn clearing_a_date_range_input_reports_none(cx: &mut TestAppContext) {
    let week = DateRange::new(january(5), january(11));
    let (cx, nights) = mount_date_range_input(cx, Some(week), |input| input);
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("Clear Stay"));
    press_settled(cx, "enter");
    assert_eq!(*nights.reported.borrow(), [None]);
    assert!(!date_calendar_shown(cx));
    assert_eq!(focused_button(cx).as_deref(), Some(EMPTY_STAY));
}

#[gpui::test]
fn a_locked_date_range_input_keeps_its_tab_stop_and_its_range(cx: &mut TestAppContext) {
    let week = DateRange::new(january(5), january(11));
    for disabled in [true, false] {
        let (cx, nights) = mount_date_range_input(cx, Some(week), move |input| {
            input.disabled(disabled).loading(!disabled)
        });
        let name = "Stay: Jan 5 – Jan 11";
        press_settled(cx, "tab");
        assert_eq!(focused_button(cx).as_deref(), Some(name), "{disabled}");
        press_settled(cx, "enter");
        assert!(!date_calendar_shown(cx), "disabled: {disabled}");
        press_settled(cx, "tab");
        assert_eq!(focused_button(cx).as_deref(), Some("After"));
        click_label(cx, name);
        click_label(cx, "Open calendar");
        assert!(!date_calendar_shown(cx), "disabled: {disabled}");
        let clear = cx.update(|window, _| window.try_find_by_label("Clear Stay").is_some());
        assert!(!clear, "disabled: {disabled}");
        assert!(nights.reported.borrow().is_empty());
    }
}

/// Presses and lets go at `at` as many times as `clicks`, in a row.
fn multi_click(cx: &mut VisualTestContext, at: (f32, f32), clicks: usize) {
    let position = point(px(at.0), px(at.1));
    for click_count in 1..=clicks {
        cx.simulate_event(gpui::MouseDownEvent {
            position,
            click_count,
            ..Default::default()
        });
        cx.simulate_event(gpui::MouseUpEvent {
            position,
            click_count,
            ..Default::default()
        });
    }
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn mount_markdown<'a>(
    cx: &'a mut TestAppContext,
    source: &'static str,
    build: impl Fn(Markdown) -> Markdown + 'static,
) -> &'a mut VisualTestContext {
    mount_in_root(cx, move || {
        build(Markdown::new("doc", source)).into_any_element()
    })
}

/// Blocks of `mermaid`, math and images drawn by the app, among others.
#[gpui::test]
fn an_app_draws_some_of_markdown_itself(cx: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_markdown(
        cx,
        "One $x+y$ two ![a cat](cat.png) three\n\n```mermaid\nA-->B\n```\n\n\
         ```mermaid\nB-->C\n```\n\n```rust\nlet a = 1;\n```\n\n$$\nz\n$$\n\n![a dog](dog.png)",
        {
            let seen = seen.clone();
            move |markdown| {
                let (codes, maths, images) = (seen.clone(), seen.clone(), seen.clone());
                let note = |seen: &Rc<RefCell<Vec<String>>>, text: String| {
                    if !seen.borrow().contains(&text) {
                        seen.borrow_mut().push(text);
                    }
                };
                markdown
                    .render_code(move |code, _, _| {
                        let language = code.language().cloned().unwrap_or_default();
                        note(&codes, format!("{language}: {}", code.code()));
                        // The same id in each: they are kept apart.
                        (language == "mermaid")
                            .then(|| Button::new("zoom", format!("Zoom {}", code.code())))
                    })
                    .render_math(move |math, _, _| {
                        note(&maths, format!("{} {}", math.value(), math.is_block()));
                        marker(if math.is_block() { 31.0 } else { 11.0 })
                    })
                    .render_image(move |image, _, _| {
                        note(&images, format!("{} {}", image.src(), image.alt()));
                        marker(17.0)
                    })
            }
        },
    );
    settle(cx);
    assert!(shows_block(cx, 11.0) && shows_block(cx, 31.0) && shows_block(cx, 17.0));
    let mut said = seen.take();
    said.sort();
    assert_eq!(
        said,
        [
            "cat.png a cat",
            "dog.png a dog",
            "mermaid: A-->B",
            "mermaid: B-->C",
            "rust: let a = 1;",
            "x+y false",
            "z true"
        ]
    );
    let zooms: Vec<_> = ["Zoom A-->B", "Zoom B-->C"]
        .map(|label| center_of_label(cx, label))
        .into();
    assert!(zooms[0].1 < zooms[1].1);
    let blocks = nodes_with_role(cx, "ScrollView").len() + nodes_with_role(cx, "Region").len();
    assert!(
        blocks <= 1,
        "a CodeBlock only for the one left to it: {blocks}"
    );
    activate(cx);
    cx.run_until_parked();
    drag(cx, (1.0, 10.0), (290.0, 10.0));
    assert_eq!(selected(cx), "One $x+y$ two a cat three");
}

#[gpui::test]
fn markdown_reads_no_math_without_a_renderer(cx: &mut TestAppContext) {
    let cx = mount_markdown(cx, "From $5 to $6, *or* $x$", |markdown| markdown);
    cx.run_until_parked();
    drag(cx, (1.0, 10.0), (290.0, 10.0));
    assert_eq!(selected(cx), "From $5 to $6, or $x$");
}

#[gpui::test]
fn a_selection_crosses_the_styles_and_rows_of_markdown(cx: &mut TestAppContext) {
    let cx = mount_markdown(
        cx,
        "Plain **bold** and `code` here, then a [link](https://example.com) at last.\n\nNext one.",
        |markdown| markdown,
    );
    let first = "Plain bold and code here, then a link at last.";
    drag(cx, (1.0, 10.0), (290.0, 30.0));
    assert_eq!(selected(cx), first);
    press(cx, "secondary-c");
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some(first));

    drag(cx, (290.0, 62.0), (1.0, 10.0));
    assert_eq!(
        selected(cx),
        format!("{first}\nNext one."),
        "backwards, over both paragraphs"
    );

    click(cx, 290.0, 200.0);
    assert_eq!(selected(cx), "", "a press elsewhere lets go");
}

#[gpui::test]
fn markdown_selects_a_word_then_its_line(cx: &mut TestAppContext) {
    let cx = mount_markdown(cx, "Plain **bold**er text  \nsecond line", |markdown| {
        markdown
    });
    // Characters are 8.4px wide here.
    multi_click(cx, (60.0, 10.0), 2);
    assert_eq!(selected(cx), "bolder", "across its styles");
    multi_click(cx, (10.0, 10.0), 2);
    assert_eq!(selected(cx), "Plain");
    multi_click(cx, (60.0, 10.0), 3);
    assert_eq!(selected(cx), "Plain bolder text");
    click(cx, 290.0, 200.0);
    assert_eq!(selected(cx), "");
}

#[gpui::test]
fn hebrew_markdown_starts_at_the_right_and_selects_from_there(cx: &mut TestAppContext) {
    let cx = mount_markdown(cx, "שלום Rust עולם\n\nEnglish", |markdown| markdown);
    multi_click(cx, (290.0, 10.0), 2);
    assert_eq!(selected(cx), "שלום");
    // Characters are 8.4px wide here, the mark that turns a line included:
    // past the first word, "Rust" still reads from its left.
    multi_click(cx, (300.0 - 8.0 * 8.4, 10.0), 2);
    assert_eq!(selected(cx), "Rust");
    drag(cx, (299.0, 10.0), (1.0, 10.0));
    assert_eq!(selected(cx), "שלום Rust עולם");
    // A block whose text reads the other way starts at the other side.
    multi_click(cx, (10.0, 42.0), 2);
    assert_eq!(selected(cx), "English");
}

#[gpui::test]
fn a_selected_citation_copies_as_its_title(cx: &mut TestAppContext) {
    let cx = mount_markdown(cx, "It grew [a] a lot.", |markdown| {
        markdown.sources([("a".to_owned(), MarkdownSource::new("Report"))])
    });
    drag(cx, (1.0, 10.0), (290.0, 10.0));
    assert_eq!(selected(cx), "It grew Report a lot.");
}

#[gpui::test]
fn text_with_tokens_reads_and_copies_as_what_it_shows(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatComposerToken, ChatTokenizedText};
    let cx = mount_in_root(cx, || {
        ChatTokenizedText::new("text", "Ask @ada to /run it")
            .tokens([
                ChatComposerToken::new("@ada", "Ada Lovelace"),
                ChatComposerToken::custom("/run", |_, _| div().size(px(12.0))),
            ])
            .into_any_element()
    });
    let shown = "Ask Ada Lovelace to /run it";
    let nodes = accessibility_tree(cx);
    assert!(
        nodes
            .as_object()
            .unwrap()
            .values()
            .any(|node| node["aria"]["value"] == shown),
        "{nodes}"
    );
    drag(cx, (1.0, 10.0), (290.0, 10.0));
    assert_eq!(selected(cx), shown);
}

#[gpui::test]
fn a_markdown_link_opens_from_each_of_its_rows_and_by_key(cx: &mut TestAppContext) {
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let opens = Rc::new(Cell::new(false));
    let cx = mount_markdown(
        cx,
        "Read [the documentation of every component there is](https://example.com/docs) now.",
        {
            let (clicks, opens) = (clicks.clone(), opens.clone());
            move |markdown| {
                let (clicks, opens) = (clicks.clone(), opens.clone());
                markdown.on_link_click(move |url, _, _| {
                    clicks.borrow_mut().push(url.to_owned());
                    opens.get()
                })
            }
        },
    );
    click(cx, 10.0, 10.0);
    assert!(clicks.borrow().is_empty(), "beside the link");
    click(cx, 80.0, 10.0);
    click(cx, 20.0, 30.0);
    assert_eq!(*clicks.borrow(), ["https://example.com/docs"; 2]);
    assert_eq!(cx.opened_url(), None, "the handler kept it");

    opens.set(true);
    activate(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(clicks.borrow().len(), 3);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
}

/// Right-clicks at `at`, chooses Copy if a menu shows it, and says what the
/// clipboard has.
fn copied_from_menu(cx: &mut VisualTestContext, at: (f32, f32)) -> Option<String> {
    cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("before".into())));
    right_click(cx, at.0, at.1);
    let rows = nodes_with_role(cx, "MenuItem");
    if rows.is_empty() {
        return None;
    }
    assert_eq!(rows.len(), 1, "{rows:?}");
    let (x, y) = center_of_label(cx, "Copy");
    hover(cx, x, y);
    click(cx, x, y);
    settle(cx);
    assert!(nodes_with_role(cx, "MenuItem").is_empty());
    clipboard(cx)
}

#[gpui::test]
fn a_right_click_on_selected_text_copies_it(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        let row = || div().h(px(40.0));
        div()
            .child(row().child(Heading::new(3, "Release notes").selectable("title")))
            .child(row().child(Text::new("Faster lists").selectable("body")))
            .child(row().child(Markdown::new("reply", "Some **bold** words")))
            .child(
                CodeBlock::new("code", "let a = 1;")
                    .copy_button(false)
                    .width(px(280.0)),
            )
            .into_any_element()
    });
    activate(cx);
    assert_eq!(copied_from_menu(cx, (20.0, 10.0)), None, "nothing selected");
    for (y, text) in [
        (10.0, "Release notes"),
        (50.0, "Faster lists"),
        (90.0, "Some bold words"),
        (140.0, "let a = 1;"),
    ] {
        drag(cx, (1.0, y), (270.0, y));
        assert_eq!(selected(cx).trim(), text);
        assert_eq!(copied_from_menu(cx, (30.0, y)).as_deref(), Some(text));
    }
}

/// The menu's row is drawn the same whatever the style of the text it copies.
#[gpui::test]
fn the_menu_to_copy_takes_no_style_from_its_text(cx: &mut TestAppContext) {
    let styled = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let styled = styled.clone();
        move || {
            let text = Text::new("Faster lists").selectable("body");
            let text = if styled.get() {
                text.role(gpui_asterism::TextRole::Code)
                    .weight(gpui_asterism::TextWeight::Bold)
                    .size(gpui_asterism::TextSize::Xl)
                    .justify(gpui_asterism::TextJustify::Center)
                    .strikethrough(true)
                    .italic()
            } else {
                text
            };
            div()
                .child(div().h(px(60.0)).w(px(280.0)).child(text))
                .into_any_element()
        }
    });
    activate(cx);
    let row = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        drag(cx, (1.0, 10.0), (279.0, 10.0));
        right_click(cx, 30.0, 10.0);
        let menu = menu_surface(cx).expect("the menu is open");
        let glyphs = cx.update(|window, _| {
            let scale = window.scale_factor();
            let mut glyphs: Vec<_> = window
                .rendered_scene()
                .monochrome_sprites
                .iter()
                .map(|sprite| sprite.bounds.map(|v| v.0 / scale))
                .filter(|glyph| glyph.origin.y >= menu.origin.y)
                .map(|glyph| (glyph.origin.x.to_bits(), glyph.size.width.to_bits()))
                .collect();
            glyphs.sort_unstable();
            glyphs
        });
        press_settled(cx, "escape");
        wait(cx, 500);
        settle(cx);
        (menu, glyphs)
    };
    let plain = row(cx);
    styled.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(row(cx), plain);
}

/// Around text of its own menu an app's `ContextMenu` opens, not Copy.
#[gpui::test]
fn an_apps_context_menu_is_ahead_of_the_one_to_copy(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        gpui_asterism::ContextMenu::new("message")
            .item(gpui_asterism::ContextMenuItem::new("Reply"))
            .w(px(280.0))
            .child(Text::new("Faster lists").selectable("body"))
            .into_any_element()
    });
    activate(cx);
    cx.run_until_parked();
    drag(cx, (1.0, 10.0), (200.0, 10.0));
    assert_eq!(selected(cx), "Faster lists");
    right_click(cx, 30.0, 10.0);
    let rows = nodes_with_role(cx, "MenuItem");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["label"], "Reply");
}

#[gpui::test]
fn panels_of_one_helper_scroll_on_their_own(cx: &mut TestAppContext) {
    use gpui_asterism::{LayoutPanel, Resizable, ResizableState};
    let resizable = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let resizable = resizable.clone();
        move || {
            let panel = |name: &'static str| {
                let panel = LayoutPanel::new()
                    .width(px(100.0))
                    .child(div().h(px(900.0)).child(Button::new(name, name)));
                if resizable.get() {
                    panel.resizable(&Resizable::new(name, ResizableState::new(100.0)))
                } else {
                    panel
                }
            };
            div()
                .h(px(200.0))
                .flex()
                .flex_col()
                .child(
                    gpui_asterism::Layout::new()
                        .start(panel("Start"))
                        .content("Content")
                        .end(panel("End")),
                )
                .into_any_element()
        }
    });
    // A screen reader finds an element each: two of one id panic.
    accessibility_tree(cx);
    for with_regions in [false, true] {
        resizable.set(with_regions);
        cx.update(|window, _| window.refresh());
        settle(cx);
        let before = center_of_label(cx, "Start");
        let end = center_of_label(cx, "End");
        cx.simulate_event(gpui::ScrollEvent {
            position: point(px(50.0), px(100.0)),
            delta: gpui::ScrollDelta::Pixels(point(px(0.0), px(-60.0))),
            ..Default::default()
        });
        settle(cx);
        assert_eq!(center_of_label(cx, "Start").1, before.1 - 60.0);
        assert_eq!(center_of_label(cx, "End"), end, "the other stays");
    }
}

/// What a click opened gives focus to the control clicked as a key closes it,
/// wherever focus was before.
#[gpui::test]
fn a_key_closes_what_a_click_opened_and_focuses_its_trigger(cx: &mut TestAppContext) {
    let build: [(&str, fn() -> AnyElement); 5] = [
        ("menu", || {
            DropdownMenu::new("field")
                .trigger(Button::new("open", "Field"))
                .child(gpui_asterism::DropdownMenuItem::new("Rename"))
                .into_any_element()
        }),
        ("selector", || {
            Selector::new("field", "Field")
                .options(["Apple", "Pear"])
                .into_any_element()
        }),
        ("searched selector", || {
            Selector::new("field", "Field")
                .options(["Apple", "Pear"])
                .has_search(true)
                .into_any_element()
        }),
        ("multi-selector", || {
            gpui_asterism::MultiSelector::new("field", "Field")
                .options(["Apple", "Pear"])
                .into_any_element()
        }),
        ("popover", || {
            gpui_asterism::Popover::new("field", Button::new("open", "Field"))
                .content(Button::new("inside", "Inside"))
                .into_any_element()
        }),
    ];
    let which = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let which = which.clone();
        move || {
            div()
                .child(div().h(px(60.0)).child(build[which.get()].1()))
                .child(Button::new("other", "Other"))
                .into_any_element()
        }
    });
    activate(cx);
    for (index, (name, _)) in build.iter().enumerate() {
        for focus_before in [false, true] {
            which.set(index);
            cx.update(|window, cx| {
                window.blur(cx);
                window.refresh();
            });
            settle(cx);
            if focus_before {
                click_label(cx, "Other");
            }
            // The selectors' triggers are below their labels.
            let y = if name.contains("select") { 45.0 } else { 15.0 };
            click(cx, 30.0, y);
            wait(cx, 500);
            settle(cx);
            press_settled(cx, "escape");
            assert_eq!(
                focused_node(cx).as_deref(),
                Some("Field"),
                "{name}, with focus elsewhere before: {focus_before}"
            );
        }
    }
}

/// The accessible name of whatever has focus.
fn focused_node(cx: &mut VisualTestContext) -> Option<String> {
    accessibility_tree(cx);
    let json = cx.update(|window, _| window.debug_a11y_tree_json());
    let tree: serde_json::Value = serde_json::from_str(&json.unwrap()).unwrap();
    let node = &tree["nodes"][tree["gpui_focus"].as_str()?]["aria"];
    node["label"].as_str().map(ToOwned::to_owned)
}

#[gpui::test]
fn tab_leaves_an_open_list_and_closes_it(cx: &mut TestAppContext) {
    fn fruit() -> Vec<gpui_asterism::SearchableItem> {
        ["Apple", "Pear"]
            .map(|name| gpui_asterism::SearchableItem::new(name, name))
            .into()
    }
    let build: [(&str, &str, fn() -> AnyElement); 4] = [
        ("selector", "Other", || {
            Selector::new("field", "Field")
                .options(["Apple", "Pear"])
                .into_any_element()
        }),
        ("multi-selector", "Other", || {
            gpui_asterism::MultiSelector::new("field", "Field")
                .options(["Apple", "Pear"])
                .into_any_element()
        }),
        ("typeahead", "Other", || {
            Typeahead::new("field", "Field", fruit())
                .has_entries_on_focus(true)
                .into_any_element()
        }),
        // Focus stays on the clear button as the value replaces its text.
        ("typeahead with a value", "Clear selection", || {
            Typeahead::new("field", "Field", fruit())
                .has_entries_on_focus(true)
                .value(fruit().remove(0))
                .into_any_element()
        }),
    ];
    let which = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let which = which.clone();
        move || {
            div()
                .child(div().h(px(60.0)).child(build[which.get()].2()))
                .child(Button::new("other", "Other"))
                .into_any_element()
        }
    });
    activate(cx);
    for (index, (name, next, _)) in build.iter().enumerate() {
        which.set(index);
        cx.update(|window, cx| {
            window.blur(cx);
            window.refresh();
        });
        settle(cx);
        click(cx, 60.0, 45.0);
        wait(cx, 500);
        settle(cx);
        press_settled(cx, "down");
        assert_eq!(nodes_with_role(cx, "ListBox").len(), 1, "{name}");
        press_settled(cx, "tab");
        wait(cx, 500);
        settle(cx);
        assert_eq!(nodes_with_role(cx, "ListBox").len(), 0, "{name}");
        assert_eq!(focused_node(cx).as_deref(), Some(*next), "{name}");
    }
}

/// A row of a list without a search field takes focus from the trigger as it
/// is clicked, which is no reason to close.
#[gpui::test]
fn a_multi_selector_stays_open_as_rows_are_clicked(cx: &mut TestAppContext) {
    let picked = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let picked = picked.clone();
        move || {
            let picked = picked.clone();
            gpui_asterism::MultiSelector::new("field", "Field")
                .options(["Apple", "Pear"])
                .on_change(move |next, _, _| picked.borrow_mut().extend(next.to_vec()))
                .into_any_element()
        }
    });
    activate(cx);
    click(cx, 60.0, 45.0);
    wait(cx, 500);
    settle(cx);
    for y in [85.0, 115.0] {
        click(cx, 60.0, y);
        wait(cx, 500);
        settle(cx);
        assert_eq!(nodes_with_role(cx, "ListBox").len(), 1);
    }
    assert_eq!(*picked.borrow(), ["Apple", "Pear"]);
}

fn menu_rows(cx: &mut VisualTestContext) -> Vec<String> {
    let mut rows: Vec<_> = nodes_with_role(cx, "MenuItem")
        .iter()
        .map(|row| row["label"].as_str().unwrap().to_owned())
        .collect();
    rows.sort();
    rows
}

#[gpui::test]
fn a_links_menu_copies_its_address(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .child(
                div()
                    .h(px(40.0))
                    .child(Link::new("docs", "Docs").href("https://a.example")),
            )
            .child(
                div()
                    .h(px(40.0))
                    .child(Link::new("undo", "Undo").on_click(|_, _, _| {})),
            )
            .child(Markdown::new("reply", "[Guide](https://b.example) here"))
            .into_any_element()
    });
    activate(cx);
    for (y, address) in [(10.0, "https://a.example"), (90.0, "https://b.example")] {
        right_click(cx, 10.0, y);
        assert_eq!(menu_rows(cx), ["Copy link"]);
        click_label(cx, "Copy link");
        settle(cx);
        assert_eq!(clipboard(cx).as_deref(), Some(address));
        assert_eq!(menu_rows(cx), [""; 0]);
    }
    right_click(cx, 10.0, 50.0);
    assert_eq!(menu_rows(cx), [""; 0], "a link that is a button has none");

    drag(cx, (1.0, 90.0), (290.0, 90.0));
    right_click(cx, 10.0, 90.0);
    assert_eq!(menu_rows(cx), ["Copy", "Copy link"]);
    click_label(cx, "Copy");
    settle(cx);
    assert_eq!(clipboard(cx).as_deref(), Some("Guide here"));
    assert_eq!(cx.opened_url(), None);
}

#[gpui::test]
fn a_focused_links_menu_opens_from_the_keyboard(cx: &mut TestAppContext) {
    let in_menu = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let in_menu = in_menu.clone();
        move || {
            let link = Link::new("docs", "Docs").href("https://a.example");
            if in_menu.get() {
                gpui_asterism::ContextMenu::new("page")
                    .item(gpui_asterism::ContextMenuItem::new("Reload"))
                    .child(link)
                    .into_any_element()
            } else {
                link.into_any_element()
            }
        }
    });
    activate(cx);
    press_settled(cx, "tab");
    press_settled(cx, "shift-f10");
    assert_eq!(menu_rows(cx), ["Copy link"]);
    press_settled(cx, "enter");
    assert_eq!(clipboard(cx).as_deref(), Some("https://a.example"));
    assert_eq!(menu_rows(cx), [""; 0]);
    assert_eq!(cx.opened_url(), None);
    press_settled(cx, "enter");
    assert_eq!(cx.opened_url().as_deref(), Some("https://a.example"));

    in_menu.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    press_settled(cx, "tab");
    for _ in 0..2 {
        press_settled(cx, "shift-f10");
        assert_eq!(menu_rows(cx), ["Reload"], "the app's is ahead");
        press_settled(cx, "escape");
        wait(cx, 500);
        settle(cx);
    }
    right_click(cx, 10.0, 10.0);
    assert_eq!(menu_rows(cx), ["Reload"]);
}

#[gpui::test]
fn dragging_from_a_markdown_link_does_not_open_it(cx: &mut TestAppContext) {
    let cx = mount_markdown(cx, "[A link](https://example.com) here", |markdown| {
        markdown
    });
    drag(cx, (2.0, 10.0), (200.0, 10.0));
    assert_eq!(cx.opened_url(), None);
    assert_eq!(selected(cx), "A link here");
}

/// What the accessibility tree says of its nodes with `role`.
fn nodes_with_role(cx: &mut VisualTestContext, role: &str) -> Vec<serde_json::Value> {
    accessibility_tree(cx)
        .as_object()
        .unwrap()
        .values()
        .map(|node| node["aria"].clone())
        .filter(|aria| aria["role"] == role)
        .collect()
}

#[gpui::test]
fn a_progress_bar_tells_how_far_it_is(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(ProgressBar::new("upload", "Upload").value(30.0).max(120.0))
            .child(ProgressBar::new("sync", "Sync").indeterminate(true))
            .into_any_element()
    });
    let mut bars = nodes_with_role(cx, "ProgressIndicator");
    bars.sort_by_key(|bar| bar["label"].to_string());
    let [sync, upload] = bars.as_slice() else {
        panic!("{bars:?}");
    };
    assert_eq!(upload["label"], "Upload");
    assert_eq!(upload["value"], "25%");
    assert_eq!(upload["numeric_value"], 30.0);
    assert_eq!(upload["max_numeric_value"], 120.0);
    assert_eq!(sync["label"], "Sync");
    assert!(sync["value"].is_null() && sync["numeric_value"].is_null());
}

#[gpui::test]
fn an_empty_state_is_a_heading_and_its_text(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(EmptyState::new("No messages").description("They show up here."))
            .child(EmptyState::new("No files").heading_level(2))
            .into_any_element()
    });
    let headings: Vec<_> = nodes_with_role(cx, "Heading")
        .iter()
        .map(|node| (node["label"].to_string(), node["level"].clone()))
        .collect();
    assert_eq!(headings.len(), 2);
    assert!(headings.contains(&("\"No messages\"".into(), 3.into())));
    assert!(headings.contains(&("\"No files\"".into(), 2.into())));
    let texts = nodes_with_role(cx, "Label");
    assert!(
        texts
            .iter()
            .any(|text| text["value"] == "They show up here.")
    );
}

#[gpui::test]
fn an_empty_selector_tells_its_placeholder(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(
                Selector::new("fruit", "Fruit")
                    .options(["Apple", "Pear"])
                    .placeholder("Pick a fruit"),
            )
            .child(
                Selector::new("tree", "Tree")
                    .options(["Oak", "Elm"])
                    .placeholder("Pick a tree")
                    .value("Oak"),
            )
            .into_any_element()
    });
    let boxes = nodes_with_role(cx, "ComboBox");
    let of = |name: &str| boxes.iter().find(|node| node["label"] == name).unwrap();
    assert_eq!(of("Fruit")["placeholder"], "Pick a fruit");
    assert!(of("Tree")["placeholder"].is_null());
    assert_eq!(of("Tree")["value"], "Oak");
}

#[gpui::test]
fn a_heading_is_announced_at_the_level_the_page_gives_it(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(Heading::new(4, "Files"))
            .child(Heading::new(4, "Done").accessibility_level(2))
            .child(Text::new("Welcome").role(TextRole::Display1).heading(1))
            .into_any_element()
    });
    let mut levels: Vec<_> = nodes_with_role(cx, "Heading")
        .iter()
        .map(|node| (node["label"].to_string(), node["level"].to_string()))
        .collect();
    levels.sort();
    assert_eq!(
        levels,
        [("\"Done\"", "2"), ("\"Files\"", "4"), ("\"Welcome\"", "1")]
            .map(|(a, b)| (a.to_owned(), b.to_owned()))
    );
}

#[gpui::test]
fn visually_hidden_text_is_announced_and_takes_no_room(cx: &mut TestAppContext) {
    use gpui_asterism::VisuallyHidden;

    let cx = mount(cx, || {
        VStack::new()
            .gap(SpacingStep::S4)
            .child(VisuallyHidden::new("Files").heading(1))
            .child(VisuallyHidden::new("3 unread"))
            .child(Button::new("first", "First"))
            .into_any_element()
    });
    let heading = &nodes_with_role(cx, "Heading")[0];
    assert_eq!(
        (&heading["label"], &heading["level"]),
        (&"Files".into(), &1.into())
    );
    let read = nodes_with_role(cx, "Label");
    assert!(
        read.iter().any(|node| node["value"] == "3 unread"),
        "{read:?}"
    );
    let top = cx.update(|window, _| window.find_by_label("First").bounds().top());
    assert_eq!(top, px(0.0), "no gap is left for what is hidden");
}

#[gpui::test]
fn markdown_tasks_are_read_only_checkboxes_named_by_their_text(cx: &mut TestAppContext) {
    let checked = |cx: &mut VisualTestContext| {
        let mut boxes: Vec<_> = nodes_with_role(cx, "CheckBox")
            .iter()
            .map(|node| (node["label"].to_string(), node["toggled"].to_string()))
            .collect();
        boxes.sort();
        boxes
    };
    // All tasks, then tasks among other items.
    for source in [
        "- [x] Write **it**\n- [ ] Ship it",
        "- [x] Write **it**\n- [ ] Ship it\n- Rest",
    ] {
        let cx = mount_markdown(cx, source, |markdown| markdown);
        let before = checked(cx);
        assert_eq!(before.len(), 2, "{source}");
        assert!(before[0].0.contains("Ship it") && before[0].1.contains("False"));
        assert!(before[1].0.contains("Write it") && before[1].1.contains("True"));
        click(cx, 8.0, 12.0);
        click(cx, 60.0, 40.0);
        assert_eq!(checked(cx), before, "a click changes nothing");
    }
}

#[gpui::test]
fn a_markdown_table_is_told_by_rows_and_selects_across_cells(cx: &mut TestAppContext) {
    let cx = mount_markdown(
        cx,
        "| Name | Count |\n| --- | ---: |\n| Alice | 12 |\n| Bob |",
        |markdown| markdown,
    );
    assert_eq!(nodes_with_role(cx, "Table").len(), 1);
    assert_eq!(nodes_with_role(cx, "Row").len(), 3);
    assert_eq!(nodes_with_role(cx, "ColumnHeader").len(), 2);
    let cells = nodes_with_role(cx, "Cell").len();
    assert!(cells == 3 || cells == 4, "{cells}");
    drag(cx, (10.0, 18.0), (298.0, 130.0));
    assert_eq!(selected(cx), "Name\nCount\nAlice\n12\nBob");
}

#[gpui::test]
fn streamed_markdown_shows_at_a_steady_pace_and_fades_in(cx: &mut TestAppContext) {
    let source = "~~One~~ ~~two~~ ~~three~~ ~~four~~ ~~five~~ ~~six~~ ~~seven~~";
    let state = Rc::new(RefCell::new((source.to_owned(), true)));
    let cx = mount_in_root(cx, {
        let state = state.clone();
        move || {
            let (source, streaming) = state.borrow().clone();
            Markdown::new("doc", source)
                .streaming(streaming)
                .into_any_element()
        }
    });
    let shown = |cx: &mut VisualTestContext| {
        nodes_with_role(cx, "Label")
            .iter()
            .filter_map(|aria| aria["value"].as_str())
            .collect::<String>()
    };
    // The least and greatest opacity of the lines through the words, as
    // these tests draw no glyphs.
    let opacities = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            let lines = &window.rendered_scene().underlines;
            assert!(!lines.is_empty());
            let alphas = lines.iter().map(|line| line.color.a);
            alphas.fold((1.0_f32, 0.0_f32), |(low, high), a| {
                (low.min(a), high.max(a))
            })
        })
    };
    let whole = "One two three four five six seven";

    assert_eq!(shown(cx), "");
    let mut lengths = vec![0];
    for _ in 0..3 {
        wait(cx, 20);
        let text = shown(cx);
        assert!(whole.starts_with(text.trim_end()), "{text:?}");
        lengths.push(text.len());
    }
    assert!(
        lengths.is_sorted() && lengths[3] < whole.len(),
        "{lengths:?}"
    );
    let (low, high) = opacities(cx);
    assert!(low < high, "the newest text is the faintest: {low} {high}");

    for _ in 0..10 {
        wait(cx, 20);
        shown(cx);
    }
    assert_eq!(shown(cx), whole);
    wait(cx, 1000);
    shown(cx);
    assert_eq!(opacities(cx).0, 1.0, "all of it is there");

    // More text goes on from there, and the end of the stream shows the rest.
    state
        .borrow_mut()
        .0
        .push_str(" And then a second one, after it.");
    wait(cx, 20);
    let text = shown(cx);
    assert!(text.starts_with(whole) && !text.ends_with("after it."));
    state.borrow_mut().1 = false;
    assert!(shown(cx).ends_with("after it."));
    assert_eq!(opacities(cx).0, 1.0);

    // Reduced motion shows what has come at once.
    *state.borrow_mut() = (String::new(), true);
    shown(cx);
    state.borrow_mut().0 = source.to_owned();
    cx.update(|_, cx| cx.set_reduce_motion(true));
    assert_eq!(shown(cx), whole);
    assert_eq!(opacities(cx).0, 1.0);
}

#[gpui::test]
fn a_markdown_image_is_named_and_copied_by_its_alternative_text(cx: &mut TestAppContext) {
    let cx = mount_markdown(
        cx,
        "See ![a chart](missing.png) here.\n\n![A photo](missing.png)",
        |markdown| markdown,
    );
    let mut names: Vec<_> = nodes_with_role(cx, "Image")
        .iter()
        .map(|aria| aria["label"].as_str().unwrap_or_default().to_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["A photo", "a chart"]);
    drag(cx, (1.0, 10.0), (299.0, 200.0));
    assert_eq!(selected(cx), "See a chart here.\nA photo");
}

#[gpui::test]
fn markdown_is_told_as_a_document(cx: &mut TestAppContext) {
    let cx = mount_markdown(
        cx,
        "## Title\n\nSome **bold** text and [a link](https://example.com).",
        |markdown| markdown,
    );
    let nodes = accessibility_tree(cx);
    let found: Vec<String> = nodes
        .as_object()
        .unwrap()
        .values()
        .map(|node| node.to_string())
        .collect();
    let has = |parts: &[&str]| {
        found
            .iter()
            .any(|node| parts.iter().all(|part| node.contains(part)))
    };
    assert!(has(&["Document"]), "{found:#?}");
    assert!(has(&["Heading", "Title"]), "{found:#?}");
    assert!(has(&["Some bold text and a link."]), "{found:#?}");
    assert!(has(&["Link", "a link"]), "{found:#?}");
}

/// A file field whose picks are its value, and every list it reported.
fn mount_file_input(
    cx: &mut TestAppContext,
    build: impl Fn(FileInput) -> FileInput + 'static,
) -> (&mut VisualTestContext, Rc<RefCell<Vec<Vec<PathBuf>>>>) {
    let reports = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let reports = reports.clone();
        move || {
            let value: Vec<PathBuf> = reports.borrow().last().cloned().unwrap_or_default();
            let reports = reports.clone();
            build(FileInput::new("photos", "Photos"))
                .value(value)
                .width(px(280.0))
                .on_change(move |files, _, _| reports.borrow_mut().push(files.to_vec()))
                .into_any_element()
        }
    });
    activate(cx);
    (cx, reports)
}

/// Picks `paths` in the open dialog, or cancels it.
fn answer_file_dialog(cx: &mut VisualTestContext, paths: Option<&[&str]>) {
    let paths = paths.map(|paths| paths.iter().map(PathBuf::from).collect());
    cx.simulate_path_prompt_response(|_| paths);
    cx.run_until_parked();
    settle(cx);
}

/// What the file field's button and its live region tell.
fn file_input_says(cx: &mut VisualTestContext) -> String {
    accessibility_tree(cx).to_string()
}

fn file_drag(cx: &mut VisualTestContext, event: FileDropEvent) {
    cx.simulate_event(event);
    cx.run_until_parked();
    settle(cx);
}

fn dragged(paths: &[&str]) -> ExternalPaths {
    ExternalPaths(paths.iter().map(PathBuf::from).collect())
}

#[gpui::test]
fn a_file_input_opens_the_dialog_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let (cx, reports) = mount_file_input(cx, |input| input);
    let (x, y) = center_of(cx, "Photos");
    click(cx, x, y);
    assert!(cx.did_prompt_for_paths());
    // One dialog at a time.
    click(cx, x, y);
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.directories && !options.multiple);
        Some(vec!["/photos/cat.png".into()])
    });
    cx.run_until_parked();
    settle(cx);
    assert!(!cx.did_prompt_for_paths());
    assert_eq!(*reports.borrow(), [[PathBuf::from("/photos/cat.png")]]);
    let said = file_input_says(cx);
    assert!(said.contains("1 file selected: cat.png"), "{said}");

    for key in ["enter", "space"] {
        press_settled(cx, key);
        assert!(cx.did_prompt_for_paths(), "{key}");
        // A dialog closed without a pick changes nothing.
        answer_file_dialog(cx, None);
        assert_eq!(reports.borrow().len(), 1, "{key}");
    }
}

#[gpui::test]
fn a_file_input_clears_its_files_and_takes_focus_back(cx: &mut TestAppContext) {
    let (cx, reports) = mount_file_input(cx, |input| input.multiple(true));
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    answer_file_dialog(cx, Some(&["/a/one.txt", "/b/two.txt"]));
    assert_eq!(reports.borrow()[0].len(), 2);
    let said = file_input_says(cx);
    assert!(said.contains("2 files selected"), "{said}");
    assert!(said.contains("one.txt, two.txt"), "{said}");

    let ringed = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let accent = cx.tokens().color.accent.hsla();
            let quads = &window.rendered_scene().quads;
            quads.iter().any(|quad| quad.border_color == accent)
        })
    };
    assert!(ringed(cx));
    // The clear button is a stop of its own, in the same border.
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("Clear Photos"));
    assert!(ringed(cx));
    cx.update(|window, cx| window.blur(cx));
    settle(cx);
    assert!(!ringed(cx));

    click_label(cx, "Clear Photos");
    assert_eq!(reports.borrow()[1], Vec::<PathBuf>::new());
    assert!(!cx.did_prompt_for_paths(), "the clear button only clears");
    assert_eq!(focused_button(cx).as_deref(), Some("Photos"));
    assert!(!file_input_says(cx).contains("selected"));
}

#[gpui::test]
fn a_file_input_leaves_out_files_that_do_not_fit(cx: &mut TestAppContext) {
    let (cx, reports) = mount_file_input(cx, |input| {
        input
            .multiple(true)
            .accept("image/*, .md")
            .max_files(1)
            .max_size(10)
    });
    let readme = concat!(env!("CARGO_MANIFEST_DIR"), "/../../README.md");
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    answer_file_dialog(cx, Some(&["/a/notes.txt", readme, "/a/b.PNG", "/a/c.md"]));
    // The files that fit are reported still, up to the most allowed.
    assert_eq!(*reports.borrow(), [[PathBuf::from("/a/b.PNG")]]);
    let said = file_input_says(cx);
    for part in ["notes.txt", "README.md", "10 B"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(!said.contains("selected"), "{said}");

    // A pick with no fit file leaves the field empty.
    press_settled(cx, "enter");
    answer_file_dialog(cx, Some(&["/a/notes.txt"]));
    assert_eq!(reports.borrow()[1], Vec::<PathBuf>::new());
    // The next good one takes the error away.
    press_settled(cx, "enter");
    answer_file_dialog(cx, Some(&["/a/c.md"]));
    let said = file_input_says(cx);
    assert!(!said.contains("notes.txt"), "{said}");
    assert!(said.contains("1 file selected: c.md"), "{said}");
}

#[gpui::test]
fn a_dropzone_takes_files_dropped_on_it(cx: &mut TestAppContext) {
    let (cx, reports) = mount_file_input(cx, |input| input.mode(FileInputMode::Dropzone));
    // A key press before must not keep the field from seeing the files.
    press_settled(cx, "tab");
    let (x, y) = center_of(cx, "Photos");
    let (inside, outside) = (point(px(x), px(y)), point(px(x), px(290.0)));
    let entered = |position| FileDropEvent::Entered {
        position,
        paths: dragged(&["/a/one.png", "/a/two.png"]),
    };
    let invites = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let fill = cx.tokens().color.accent_muted.hsla();
            let quads = &window.rendered_scene().quads;
            quads
                .iter()
                .any(|quad| quad.background.as_solid() == Some(fill))
        })
    };
    assert!(!invites(cx));
    file_drag(cx, entered(outside));
    assert!(!invites(cx), "not over the field yet");
    file_drag(cx, FileDropEvent::Pending { position: inside });
    assert!(invites(cx));
    file_drag(cx, FileDropEvent::Pending { position: outside });
    assert!(!invites(cx));
    file_drag(cx, FileDropEvent::Submit { position: outside });
    assert!(reports.borrow().is_empty());

    file_drag(cx, entered(inside));
    assert!(invites(cx));
    file_drag(cx, FileDropEvent::Exited);
    assert!(!invites(cx));

    file_drag(cx, entered(inside));
    file_drag(cx, FileDropEvent::Submit { position: inside });
    assert!(!cx.did_prompt_for_paths());
    // It holds one file.
    assert_eq!(*reports.borrow(), [[PathBuf::from("/a/one.png")]]);
}

#[gpui::test]
fn a_one_line_or_locked_file_input_takes_no_drops(cx: &mut TestAppContext) {
    let build: Rc<Cell<fn(FileInput) -> FileInput>> = Rc::new(Cell::new(|input| input));
    let (cx, reports) = mount_file_input(cx, {
        let build = build.clone();
        move |input| build.get()(input)
    });
    let variants: [fn(FileInput) -> FileInput; 3] = [
        |input| input,
        |input| input.mode(FileInputMode::Dropzone).disabled(true),
        |input| input.mode(FileInputMode::Dropzone).loading(true),
    ];
    for (n, variant) in variants.into_iter().enumerate() {
        build.set(variant);
        cx.update(|window, _| window.refresh());
        settle(cx);
        let (x, y) = center_of(cx, "Photos");
        let position = point(px(x), px(y));
        let paths = dragged(&["/a/one.png"]);
        file_drag(cx, FileDropEvent::Entered { position, paths });
        file_drag(cx, FileDropEvent::Submit { position });
        assert!(reports.borrow().is_empty(), "variant {n}");
    }
    // A busy field keeps its tab stop, but opens nothing.
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("Photos"));
    press_settled(cx, "enter");
    assert!(!cx.did_prompt_for_paths());
}

#[gpui::test]
fn a_file_input_describes_itself(cx: &mut TestAppContext) {
    let (cx, _) = mount_file_input(cx, |input| {
        input
            .description("PNG only")
            .required(true)
            .status(InputStatus::error("Add a photo"))
    });
    let buttons = nodes_with_role(cx, "Button");
    let description = buttons[0]["description"].to_string();
    for part in ["PNG only", "Add a photo"] {
        assert!(description.contains(part), "{description}");
    }
    let nodes = written_nodes(cx);
    assert!(nodes.iter().any(|node| node.invalid().is_some()));
    assert!(!nodes.iter().any(|node| node.is_disabled()));
}

#[gpui::test]
fn a_loading_file_input_tells_it_is_busy_and_disabled(cx: &mut TestAppContext) {
    let (cx, _) = mount_file_input(cx, |input| input.loading(true));
    let nodes = written_nodes(cx);
    assert!(
        nodes
            .iter()
            .any(|node| node.is_disabled() && node.is_busy())
    );
}

mod animated_layout {
    //! Sections that unfold and rows that glide.

    use super::*;

    fn step(cx: &mut VisualTestContext, ms: u64) {
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn top(cx: &mut VisualTestContext, label: &str) -> f32 {
        center_of(cx, label).1
    }

    /// `content` over a button named After, which it moves along.
    fn over_after(content: impl IntoElement) -> AnyElement {
        div()
            .w(px(260.0))
            .child(content)
            .child(Button::new("after", "After"))
            .into_any_element()
    }

    /// Checks that After goes to where it was from `there` step by step,
    /// never past either end.
    fn glides_back(cx: &mut VisualTestContext, from: f32, to: f32) {
        let start = top(cx, "After");
        assert!((start - from).abs() < 1.0, "starts at {start}, not {from}");
        let mut last = start;
        let mut between = 0;
        for _ in 0..100 {
            step(cx, 16);
            let now = top(cx, "After");
            assert!((to - from) * (now - last) >= 0.0, "went back");
            if (now - from).abs() > 1.0 && (now - to).abs() > 1.0 {
                between += 1;
            }
            last = now;
        }
        assert!((last - to).abs() < 0.01, "ends at {last}, not {to}");
        assert!(between > 3, "only {between} frames in between");
    }

    fn section(animated: bool) -> impl Fn() -> AnyElement + 'static {
        move || {
            over_after(
                Collapsible::new("details", "Details")
                    .animated_layout(animated)
                    .child(Button::new("inside", "Inside")),
            )
        }
    }

    #[gpui::test]
    fn a_status_message_slides_in_on_a_field_already_shown(cx: &mut TestAppContext) {
        let wrong = Rc::new(Cell::new(true));
        let cx = mount(cx, {
            let wrong = wrong.clone();
            move || {
                Switch::new("wifi", "Wi-Fi")
                    .when(wrong.get(), |this| {
                        this.status(InputStatus::error("No network"))
                    })
                    .into_any_element()
            }
        });
        let message = |cx: &mut VisualTestContext| layer_surface(cx, |t| t.color.error_muted);
        let show = |cx: &mut VisualTestContext, next: bool| {
            wrong.set(next);
            cx.update(|window, _| window.refresh());
            step(cx, 0);
        };
        let rest = message(cx).expect("the message shows");
        assert_eq!(rest.0, 1.0, "drawn with the switch, it does not animate");

        show(cx, false);
        assert_eq!(message(cx), None);
        show(cx, true);
        assert_eq!(message(cx), None, "starts out clear");
        step(cx, 16);
        let (opacity, top) = message(cx).expect("the message shows");
        assert!(opacity < 0.5 && top < rest.1 - 2.0, "{opacity} at {top}");
        step(cx, 50);
        let (halfway, lower) = message(cx).expect("the message shows");
        assert!(halfway > opacity && halfway < 1.0 && lower > top && lower < rest.1);
        step(cx, 500);
        assert_eq!(message(cx), Some(rest));

        cx.update(|_, cx| cx.set_reduce_motion(true));
        show(cx, false);
        show(cx, true);
        assert_eq!(message(cx), Some(rest), "at once");
    }

    #[gpui::test]
    fn a_nested_side_nav_item_unfolds(cx: &mut TestAppContext) {
        let cx = mount(cx, || {
            over_after(
                gpui_asterism::SideNavItem::new("group", "Projects")
                    .collapsible(true)
                    .child(gpui_asterism::SideNavItem::new("alpha", "Alpha")),
            )
        });
        let open = top(cx, "After");
        let row = top(cx, "Alpha") - top(cx, "Projects");
        click(cx, 20.0, 12.0);
        glides_back(cx, open, open - row);
        assert!(
            cx.update(|window, _| window.try_find_by_label("Alpha").is_none()),
            "a closed section is out of reach"
        );
        click(cx, 20.0, 12.0);
        glides_back(cx, open - row, open);
        cx.update(|_, cx| cx.set_reduce_motion(true));
        click(cx, 20.0, 12.0);
        step(cx, 0);
        assert!((top(cx, "After") - (open - row)).abs() < 0.01, "at once");
    }

    #[gpui::test]
    fn a_collapsible_unfolds(cx: &mut TestAppContext) {
        let cx = mount(cx, section(true));
        let open = top(cx, "After");
        click(cx, 20.0, 8.0);
        glides_back(cx, open, open - 36.0);
        let closed = top(cx, "After");
        assert!(
            cx.update(|window, _| window.try_find_by_label("Inside").is_none()),
            "closed content is out of reach"
        );
        click(cx, 20.0, 8.0);
        glides_back(cx, closed, open);
    }

    #[gpui::test]
    fn a_collapsible_opens_at_once_by_default_or_with_reduced_motion(cx: &mut TestAppContext) {
        let cx = mount(cx, section(false));
        let open = top(cx, "After");
        click(cx, 20.0, 8.0);
        assert!((top(cx, "After") - (open - 36.0)).abs() < 0.01);
    }

    #[gpui::test]
    fn reduced_motion_keeps_sections_and_rows_still(cx: &mut TestAppContext) {
        let cx = mount(cx, section(true));
        cx.update(|_, cx| cx.set_reduce_motion(true));
        let open = top(cx, "After");
        click(cx, 20.0, 8.0);
        assert!((top(cx, "After") - (open - 36.0)).abs() < 0.01);
    }

    #[gpui::test]
    fn a_tree_row_unfolds_its_children(cx: &mut TestAppContext) {
        let cx = mount_in_root(cx, || {
            over_after(
                TreeList::new("files").animated_layout(true).items([
                    TreeListItem::new("src", "src").items([
                        TreeListItem::new("ui", "ui")
                            .expanded(true)
                            .item(TreeListItem::new("list", "list.rs")),
                        TreeListItem::new("lib", "lib.rs"),
                    ]),
                    TreeListItem::new("readme", "README.md"),
                ]),
            )
        });
        activate(cx);
        let closed = top(cx, "After");
        let row = top(cx, "README.md") - top(cx, "src");
        press(cx, "tab");
        press(cx, "right");
        glides_back(cx, closed, closed + 3.0 * row);
        assert!((top(cx, "list.rs") - top(cx, "src") - 2.0 * row).abs() < 0.01);

        // On its way out a row takes no focus: Down goes to the row after.
        press(cx, "left");
        step(cx, 32);
        assert!(top(cx, "After") > closed + 1.0, "still folding");
        press(cx, "down");
        let focused = cx.update(|window, _| {
            window
                .find_all_by_role(Role::TreeItem)
                .iter()
                .find(|row| row.focused() == Some(true))
                .and_then(|row| row.label().map(|label| label.to_string()))
        });
        assert_eq!(focused.as_deref(), Some("README.md"));
        for _ in 0..60 {
            step(cx, 16);
        }
        assert!((top(cx, "After") - closed).abs() < 0.01);
    }

    #[gpui::test]
    fn a_tables_detail_panel_unfolds(cx: &mut TestAppContext) {
        let open = Rc::new(RefCell::new(None::<SharedString>));
        let cx = mount(cx, {
            move || {
                let row = |key: &'static str| {
                    TableRow::new(key)
                        .label(key)
                        .expanded(open.borrow().as_deref() == Some(key))
                        .detail(Button::new(format!("in-{key}"), format!("In {key}")))
                        .cell(TableCell::new(Button::new(key, key)))
                };
                // The card's border trims the last row's padding.
                over_after(
                    Card::new().child(
                        Table::new("people")
                            .animated_layout(true)
                            .on_toggle_expand({
                                let open = open.clone();
                                move |(key, next), window, _| {
                                    *open.borrow_mut() = next.then(|| key.clone());
                                    window.refresh();
                                }
                            })
                            .columns([TableColumn::new("name", "Name")])
                            .rows([row("Ada"), row("Alan")]),
                    ),
                )
            }
        });
        // The row's chevron is in its first column.
        let toggle = |cx: &mut VisualTestContext, name: &str| {
            let y = top(cx, name);
            click(cx, 22.0, y);
        };
        let closed = top(cx, "After");
        for (name, below) in [("Ada", "Alan"), ("Alan", "After")] {
            let rest = top(cx, below);
            toggle(cx, name);
            for _ in 0..60 {
                step(cx, 16);
            }
            let opened = top(cx, "After");
            assert!(opened > closed + 40.0, "{name} opens");
            assert!(top(cx, below) > rest + 40.0, "{name} moves what follows");
            toggle(cx, name);
            glides_back(cx, opened, closed);
            let inside = format!("In {name}");
            assert!(
                cx.update(|window, _| window.try_find_by_label(&inside).is_none()),
                "a closed panel is out of reach"
            );
            toggle(cx, name);
            glides_back(cx, closed, opened);
            toggle(cx, name);
            glides_back(cx, opened, closed);
        }

        cx.update(|_, cx| cx.set_reduce_motion(true));
        toggle(cx, "Ada");
        step(cx, 0);
        assert!(top(cx, "After") > closed + 40.0, "at once");
    }

    fn rows(order: &Rc<RefCell<Vec<&'static str>>>) -> impl Fn() -> AnyElement + use<> {
        let order = order.clone();
        move || {
            over_after(
                List::new("rows")
                    .animated_layout(true)
                    .items(order.borrow().iter().map(|&key| {
                        ListItem::new(key, "Row")
                            .item_key(key)
                            .end_content(Button::new(key, key))
                    })),
            )
        }
    }

    #[gpui::test]
    fn list_rows_glide_to_their_new_places(cx: &mut TestAppContext) {
        let order = Rc::new(RefCell::new(vec!["a", "b", "c"]));
        let cx = mount(cx, rows(&order));
        let (a, b, c) = (top(cx, "a"), top(cx, "b"), top(cx, "c"));
        let after = top(cx, "After");

        // Reordered: each row starts where it was.
        *order.borrow_mut() = vec!["c", "a", "b"];
        step(cx, 0);
        for (label, was) in [("a", a), ("b", b), ("c", c)] {
            assert!((top(cx, label) - was).abs() < 0.01, "{label} jumped");
        }
        step(cx, 100);
        let midway = top(cx, "c");
        assert!(midway > a + 1.0 && midway < c - 1.0);
        assert!((top(cx, "After") - after).abs() < 0.01);

        // Sent back on the way, they start from there.
        *order.borrow_mut() = vec!["a", "b", "c"];
        step(cx, 0);
        assert!((top(cx, "c") - midway).abs() < 0.01);
        for _ in 0..60 {
            step(cx, 16);
        }
        assert_eq!((top(cx, "a"), top(cx, "c")), (a, c));

        // Added and removed: what follows moves along.
        *order.borrow_mut() = vec!["d", "a", "b", "c"];
        step(cx, 0);
        assert!((top(cx, "a") - a).abs() < 0.01);
        glides_back(cx, after, after + (b - a));
        assert_eq!(top(cx, "a"), b);
        *order.borrow_mut() = vec!["a", "c"];
        step(cx, 0);
        glides_back(cx, after + (b - a), after - (b - a));
        assert_eq!(top(cx, "c"), b);
    }

    #[gpui::test]
    fn a_dropped_row_glides_from_the_pointer(cx: &mut TestAppContext) {
        let order = Rc::new(RefCell::new(vec!["a", "b", "c"]));
        let cx = mount(cx, {
            let order = order.clone();
            move || {
                let moves = order.clone();
                let reorderable = Reorderable::new(move |step, window, _| {
                    let mut rows = moves.borrow_mut();
                    let at = rows.iter().position(|r| *r == step.key.as_ref()).unwrap();
                    let row = rows.remove(at);
                    rows.insert(step.to, row);
                    window.refresh();
                });
                let items = order.borrow().clone().into_iter().map(|key| {
                    ListItem::new(key, "Row")
                        .item_key(key)
                        .end_content(Button::new(key, key))
                });
                div()
                    .w(px(240.0))
                    .child(
                        List::new("rows")
                            .animated_layout(true)
                            .reorderable(reorderable)
                            .items(items),
                    )
                    .into_any_element()
            }
        });
        let (first, last) = (top(cx, "a"), top(cx, "c"));
        let at = |y: f32| point(px(HANDLE_X), px(y));
        cx.simulate_mouse_down(at(first), MouseButton::Left, Modifiers::default());
        step(cx, 0);
        // Held between the last two rows, past the middle one's center.
        let between = f32::midpoint(first, last) + 9.0;
        for y in [first + 4.0, between - 10.0, between] {
            cx.simulate_mouse_move(at(y), Some(MouseButton::Left), Modifiers::default());
            step(cx, 0);
        }
        assert!((top(cx, "a") - between).abs() < 0.01);
        cx.simulate_mouse_up(at(between), MouseButton::Left, Modifiers::default());
        step(cx, 0);
        assert_eq!(*order.borrow(), ["b", "a", "c"]);
        assert!((top(cx, "a") - between).abs() < 0.01, "left the pointer");
        let middle = f32::midpoint(first, last);
        assert!((top(cx, "b") - middle).abs() < 0.01, "b jumped");
        for _ in 0..60 {
            step(cx, 16);
        }
        assert!((top(cx, "a") - middle).abs() < 0.01);
        assert!((top(cx, "b") - first).abs() < 0.01);
    }

    #[gpui::test]
    fn a_row_gliding_over_others_still_takes_clicks(cx: &mut TestAppContext) {
        let order = Rc::new(RefCell::new(vec!["a", "b", "c"]));
        let clicked = Rc::new(Cell::new(0));
        let cx = mount(cx, {
            let (order, clicked) = (order.clone(), clicked.clone());
            move || {
                List::new("rows")
                    .animated_layout(true)
                    .items(order.borrow().iter().map(|&key| {
                        let clicked = clicked.clone();
                        ListItem::new(key, "Row").item_key(key).end_content(
                            Button::new(key, key).on_click(move |_, _, _| {
                                if key == "c" {
                                    clicked.set(clicked.get() + 1);
                                }
                            }),
                        )
                    }))
                    .into_any_element()
            }
        });
        *order.borrow_mut() = vec!["c", "a", "b"];
        step(cx, 0);
        step(cx, 48);
        let (x, y) = center_of(cx, "c");
        click(cx, x, y);
        assert_eq!(clicked.get(), 1);
    }
}

/// On Linux the system's appearance is only known once a window opens, before
/// the effects of the app's startup have run.
#[gpui::test]
fn an_observer_from_startup_sees_the_first_windows_appearance(cx: &mut TestAppContext) {
    let seen = Rc::new(Cell::new(None));
    cx.update(|cx| {
        gpui_asterism::init(cx);
        let seen = seen.clone();
        cx.observe_global::<Theme>(move |cx| seen.set(Some(cx.theme().mode())))
            .detach();
        Theme::sync_system_appearance(gpui_asterism::WindowAppearance::Dark, cx);
    });
    assert_eq!(seen.get(), Some(Mode::Dark));
}

/// macOS shows the menus itself.
#[cfg(not(target_os = "macos"))]
mod menu_bar {
    use super::*;
    use gpui_asterism::{FocusHandle, KeyBinding, Menu, MenuBar, MenuItem, actions};

    actions!(menu_bar_tests, [New, Rename, Missing, Wrap]);

    /// An app with a File, an empty, and an Edit menu, whose only field
    /// handles `Rename`. Returns the field's focus and what ran.
    fn mount_menus(
        cx: &mut TestAppContext,
    ) -> (
        &mut VisualTestContext,
        FocusHandle,
        Rc<RefCell<Vec<&'static str>>>,
    ) {
        let ran = Rc::new(RefCell::new(Vec::new()));
        let field = cx.update(|cx| {
            cx.on_action({
                let ran = ran.clone();
                move |_: &New, _| ran.borrow_mut().push("new")
            });
            cx.on_action({
                let ran = ran.clone();
                move |_: &Wrap, _| ran.borrow_mut().push("wrap")
            });
            cx.bind_keys([
                KeyBinding::new("ctrl-n", New, None),
                KeyBinding::new("ctrl-k ctrl-r", Rename, Some("Field")),
            ]);
            cx.set_menus([
                Menu::new("File").items([
                    MenuItem::separator(),
                    MenuItem::action("New", New),
                    MenuItem::action("Missing", Missing),
                    MenuItem::submenu(Menu::new("Recent").items([MenuItem::action("Again", New)])),
                ]),
                Menu::new("Empty"),
                Menu::new("Edit").items([
                    MenuItem::action("Rename", Rename),
                    MenuItem::action("Wrap lines", Wrap).checked(true),
                ]),
            ]);
            cx.focus_handle()
        });
        let cx = mount_in_root(cx, {
            let (field, ran) = (field.clone(), ran.clone());
            move || {
                let ran = ran.clone();
                div()
                    .child(MenuBar::new("bar"))
                    .child(
                        div()
                            .id("field")
                            .key_context("Field")
                            .track_focus(&field)
                            .on_action(move |_: &Rename, _, _| ran.borrow_mut().push("rename"))
                            .size(px(40.0)),
                    )
                    .into_any_element()
            }
        });
        activate(cx);
        cx.update(|window, cx| window.focus(&field, cx));
        settle(cx);
        (cx, field, ran)
    }

    /// The rows of the open menu and whether each is disabled.
    fn rows(cx: &mut VisualTestContext) -> Vec<(String, bool)> {
        cx.update(|window, _| {
            [Role::MenuItem, Role::MenuItemCheckBox]
                .into_iter()
                .flat_map(|role| window.find_all_by_role(role))
                .map(|row| {
                    (
                        row.label().unwrap().to_string(),
                        row.disabled() == Some(true),
                    )
                })
                .filter(|(label, _)| !["File", "Empty", "Edit"].contains(&label.as_str()))
                .collect()
        })
    }

    fn focused(cx: &mut VisualTestContext, handle: &FocusHandle) -> bool {
        cx.update(|window, _| handle.is_focused(window))
    }

    #[gpui::test]
    fn a_menu_bar_runs_actions_where_focus_was(cx: &mut TestAppContext) {
        let (cx, field, ran) = mount_menus(cx);
        click_label(cx, "Edit");
        assert_eq!(
            rows(cx),
            [
                ("Rename".to_owned(), false),
                ("Wrap lines".to_owned(), false)
            ]
        );
        click_label(cx, "Rename");
        settle(cx);
        assert_eq!(*ran.borrow(), ["rename"]);
        assert!(rows(cx).is_empty(), "choosing closes the menu");
        assert!(focused(cx, &field), "and gives focus back");

        // Without the field, nothing handles `Rename`.
        cx.update(|window, cx| window.blur(cx));
        settle(cx);
        click_label(cx, "Edit");
        assert!(rows(cx)[0].1);
        click_label(cx, "Wrap lines");
        assert_eq!(*ran.borrow(), ["rename", "wrap"]);
    }

    #[gpui::test]
    fn a_menu_bar_moves_between_menus(cx: &mut TestAppContext) {
        let (cx, field, ran) = mount_menus(cx);
        let open = |cx: &mut VisualTestContext| rows(cx).first().map(|(label, _)| label.clone());
        // The keyboard passes over the empty menu, and wraps.
        press_settled(cx, "f10");
        assert_eq!(open(cx).as_deref(), Some("New"));
        assert!(rows(cx)[1].1, "nothing handles Missing");
        press_settled(cx, "right");
        settle(cx);
        assert_eq!(open(cx).as_deref(), Some("Rename"));
        press_settled(cx, "right");
        settle(cx);
        assert_eq!(open(cx).as_deref(), Some("New"));
        press_settled(cx, "left");
        settle(cx);
        assert_eq!(open(cx).as_deref(), Some("Rename"));
        press_settled(cx, "enter");
        settle(cx);
        assert_eq!(*ran.borrow(), ["rename"], "the first row had focus");
        assert!(focused(cx, &field));

        press_settled(cx, "f10");
        press_settled(cx, "right");
        settle(cx);
        press_settled(cx, "escape");
        settle(cx);
        assert_eq!(open(cx), None);
        assert!(focused(cx, &field), "Escape gives focus back after a move");

        // The pointer opens menus as it goes once one is open.
        let at = center_of(cx, "Edit");
        let hover = |cx: &mut VisualTestContext| {
            cx.simulate_mouse_move(point(px(at.0), px(at.1)), None, Modifiers::default());
            settle(cx);
            settle(cx);
        };
        hover(cx);
        assert_eq!(open(cx), None);
        click_label(cx, "File");
        assert_eq!(open(cx).as_deref(), Some("New"));
        hover(cx);
        assert_eq!(open(cx).as_deref(), Some("Rename"));
        click(cx, at.0, at.1);
        settle(cx);
        assert_eq!(open(cx), None, "a second press closes it");
        assert!(focused(cx, &field));
    }

    #[gpui::test]
    fn a_press_goes_through_a_menu_bar_to_the_row_it_is_let_go_on(cx: &mut TestAppContext) {
        let left = MouseButton::Left;
        let (cx, field, ran) = mount_menus(cx);
        let (x, y) = center_of(cx, "File");
        hold(cx, point(px(x), px(y)), left);
        slide_to(cx, "Edit", left);
        wait(cx, 500);
        settle(cx);
        let at = slide_to(cx, "Wrap lines", left);
        let_go(cx, at, left);
        assert_eq!(*ran.borrow(), ["wrap"]);
        assert!(rows(cx).is_empty());
        assert!(focused(cx, &field));

        // Let go on a sub-menu's row, its flyout stays open.
        hold(cx, point(px(x), px(y)), left);
        let at = slide_to(cx, "Recent", left);
        let_go(cx, at, left);
        settle(cx);
        assert!(rows(cx).iter().any(|(label, _)| label == "Again"));
        assert_eq!(ran.borrow().len(), 1);
    }

    #[gpui::test]
    fn a_right_arrow_opens_a_sub_menu_before_the_next_menu(cx: &mut TestAppContext) {
        let (cx, _, ran) = mount_menus(cx);
        press_settled(cx, "f10");
        press_settled(cx, "end");
        press_settled(cx, "right");
        settle(cx);
        assert!(rows(cx).iter().any(|(label, _)| label == "Again"));
        press_settled(cx, "left");
        assert!(!rows(cx).iter().any(|(label, _)| label == "Again"));
        press_settled(cx, "right");
        settle(cx);
        press_settled(cx, "enter");
        settle(cx);
        assert_eq!(*ran.borrow(), ["new"]);
    }

    #[gpui::test]
    fn a_menu_bar_goes_right_to_left(cx: &mut TestAppContext) {
        let (cx, _, _) = mount_menus(cx);
        cx.update(|window, cx| {
            gpui_asterism::base::LayoutDirection::Rtl.set_global(cx);
            window.refresh();
        });
        settle(cx);
        assert!(center_of(cx, "File").0 > center_of(cx, "Edit").0);
        press_settled(cx, "f10");
        press_settled(cx, "left");
        settle(cx);
        assert_eq!(rows(cx)[0].0, "Rename");
    }
}

#[cfg(target_os = "linux")]
mod title_bar {
    use super::*;
    use gpui_asterism::{Decorations, TitleBar};

    #[gpui::test]
    fn a_title_bar_draws_buttons_only_where_the_system_draws_none(cx: &mut TestAppContext) {
        let closed = Rc::new(Cell::new(0));
        let cx = mount(cx, {
            let closed = closed.clone();
            move || {
                let closed = closed.clone();
                TitleBar::new("bar")
                    .title("Notes")
                    .on_close(move |_, _, _| closed.set(closed.get() + 1))
                    .into_any_element()
            }
        });
        let buttons = |cx: &mut VisualTestContext| -> Vec<String> {
            cx.update(|window, _| {
                window
                    .find_all_by_role(Role::Button)
                    .iter()
                    .map(|button| button.label().unwrap().to_string())
                    .collect()
            })
        };
        assert!(buttons(cx).is_empty());
        let decorate = |cx: &mut VisualTestContext, decorations| {
            let window = cx.update(|window, _| window.window_handle());
            cx.simulate_window_decorations_change(window, decorations);
            cx.run_until_parked();
            settle(cx);
        };
        let tiling = gpui_asterism::Tiling::default();
        decorate(cx, Decorations::Client { tiling });
        assert_eq!(buttons(cx), ["Minimize", "Maximize", "Close"]);
        click_label(cx, "Close");
        assert_eq!(closed.get(), 1);
        decorate(cx, Decorations::Server);
        assert!(buttons(cx).is_empty());
    }
}

mod lightbox {
    use super::*;
    use gpui::{Bounds, Image, ImageFormat, PinchEvent, Pixels, TouchPhase, size};
    use gpui_asterism::{Lightbox, LightboxMedia};

    const LONG: &str = "The lake an hour after dawn, before the wind came up and the ridge that \
                        had stood in the water all night went to pieces under the first boat of \
                        the day. It took ten minutes to come back together.";

    /// A viewer of photos of 400 by 200, and what it told its owner.
    #[derive(Clone)]
    struct Shown {
        open: Rc<Cell<bool>>,
        zoom: bool,
        captions: &'static [&'static str],
        width: Rc<Cell<u32>>,
        turned: Rc<RefCell<Vec<usize>>>,
    }

    impl Shown {
        fn new(captions: &'static [&'static str], zoom: bool) -> Self {
            Self {
                open: Rc::new(Cell::new(false)),
                zoom,
                captions,
                width: Rc::new(Cell::new(400)),
                turned: Rc::default(),
            }
        }

        fn build(&self) -> AnyElement {
            let svg = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' width='{}' height='200'/>",
                self.width.get()
            );
            let image = std::sync::Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into()));
            let (open, close, turned) = (self.open.clone(), self.open.clone(), self.turned.clone());
            let media = self.captions.iter().enumerate();
            div()
                .child(Button::new("opener", "Open").on_click(move |_, _, _| open.set(true)))
                .child(
                    Lightbox::new("photos")
                        .open(self.open.get())
                        .on_open_change(move |open, _, _| close.set(*open))
                        .on_index_change(move |index, _, _| turned.borrow_mut().push(*index))
                        .has_zoom(self.zoom)
                        .media(media.map(|(n, caption)| {
                            LightboxMedia::new(image.clone(), format!("Photo {}", n + 1))
                                .caption(*caption)
                        })),
                )
                .into_any_element()
        }

        /// Mounts it and opens it with the keyboard.
        fn open(self, cx: &mut TestAppContext) -> &mut VisualTestContext {
            let cx = mount_in_root(cx, move || self.build());
            cx.update(|_, cx| cx.set_reduce_motion(true));
            activate(cx);
            press(cx, "tab");
            press(cx, "enter");
            cx.run_until_parked();
            settle(cx);
            cx
        }
    }

    fn photo(cx: &mut VisualTestContext) -> Bounds<Pixels> {
        settle(cx);
        cx.update(|window, _| window.find_all_by_role(Role::Image)[0].bounds())
    }

    fn width(cx: &mut VisualTestContext) -> f32 {
        photo(cx).size.width.into()
    }

    fn double_click(cx: &mut VisualTestContext, at: gpui::Point<Pixels>) {
        for click_count in [1, 2] {
            cx.simulate_event(gpui::MouseDownEvent {
                position: at,
                button: MouseButton::Left,
                click_count,
                ..Default::default()
            });
            cx.simulate_event(gpui::MouseUpEvent {
                position: at,
                button: MouseButton::Left,
                click_count,
                ..Default::default()
            });
        }
        settle(cx);
    }

    #[gpui::test]
    fn it_opens_on_its_close_button_and_gives_focus_back(cx: &mut TestAppContext) {
        let shown = Shown::new(&[""], false);
        let open = shown.open.clone();
        let cx = shown.open(cx);
        assert!(open.get());
        assert_eq!(focused_button(cx).as_deref(), Some("Close"));
        let images = nodes_with_role(cx, "Image");
        assert_eq!(images.len(), 1, "the photo is read out: {images:?}");
        press(cx, "enter");
        settle(cx);
        assert!(!open.get(), "Enter presses the close button");
        assert_eq!(focused_button(cx).as_deref(), Some("Open"));

        press(cx, "enter");
        settle(cx);
        assert!(open.get());
        press(cx, "escape");
        assert!(!open.get(), "Escape closes it");
    }

    #[gpui::test]
    fn a_click_beside_the_photo_closes_it(cx: &mut TestAppContext) {
        let shown = Shown::new(&["At dusk"], false);
        let open = shown.open.clone();
        let cx = shown.open(cx);
        let photo = photo(cx);
        assert_eq!(photo.size, size(px(400.0), px(200.0)), "at its own size");
        let center = photo.center();
        click(cx, center.x.into(), center.y.into());
        assert!(open.get(), "a click on the photo does not");
        let bottom = cx.update(|window, _| window.viewport_size().height);
        click(cx, center.x.into(), f32::from(bottom) - 20.0);
        assert!(open.get(), "nor one on its caption");
        click(cx, f32::from(photo.left()) - 20.0, center.y.into());
        assert!(!open.get());
    }

    #[gpui::test]
    fn arrows_and_buttons_turn_to_the_photos_there_are(cx: &mut TestAppContext) {
        let shown = Shown::new(&["", "", ""], false);
        let turned = shown.turned.clone();
        let cx = shown.open(cx);
        press_settled(cx, "left");
        assert!(turned.borrow().is_empty(), "nothing before the first");
        press_settled(cx, "right");
        assert!(says(cx, "Photo 2, 2 of 3"), "{:?}", announced(cx));
        click_label(cx, "Next");
        click_label(cx, "Next");
        press_settled(cx, "right");
        assert_eq!(*turned.borrow(), [1, 2], "nothing after the last");
        click_label(cx, "Previous");
        assert_eq!(*turned.borrow(), [1, 2, 1]);
    }

    #[gpui::test]
    fn right_to_left_the_left_arrow_goes_on(cx: &mut TestAppContext) {
        let shown = Shown::new(&["", ""], false);
        let turned = shown.turned.clone();
        let cx = shown.open(cx);
        cx.update(|window, cx| {
            gpui_asterism::base::LayoutDirection::Rtl.set_global(cx);
            window.refresh();
        });
        settle(cx);
        let (next, _) = center_of(cx, "Next");
        let (previous, _) = center_of(cx, "Previous");
        assert!(next < previous, "the next button is on the left");
        press_settled(cx, "left");
        press_settled(cx, "right");
        assert_eq!(*turned.borrow(), [1, 0]);
    }

    #[gpui::test]
    fn tab_goes_through_it_in_reading_order(cx: &mut TestAppContext) {
        let shown = Shown::new(&["", LONG, ""], true);
        let cx = shown.open(cx);
        press_settled(cx, "right");
        let mut order = Vec::new();
        for _ in 0..6 {
            order.push(focused_button(cx).unwrap_or_default());
            press_settled(cx, "tab");
        }
        let expected = ["Close", "Previous", "Zoom", "more", "Next", "Close"];
        assert_eq!(order, expected);
    }

    #[gpui::test]
    fn the_keyboard_zooms_and_pans(cx: &mut TestAppContext) {
        let cx = Shown::new(&["", ""], true).open(cx);
        let fitted = photo(cx);
        press(cx, "+");
        assert_eq!(width(cx), 800.0);
        let said = "Zoomed in, use arrow keys to pan";
        assert!(says(cx, said), "{:?}", announced(cx));
        press(cx, "+");
        assert_eq!(width(cx), 800.0, "it zooms once");
        press(cx, "-");
        assert_eq!(photo(cx), fitted);
        assert!(says(cx, "Zoomed out"), "{:?}", announced(cx));

        // Close, then the photo.
        press_settled(cx, "tab");
        press_settled(cx, "enter");
        assert_eq!(width(cx), 800.0);
        press(cx, "0");
        assert_eq!(photo(cx), fitted);
        press_settled(cx, "right");
        press(cx, "+");
        press_settled(cx, "right");
        assert_eq!(width(cx), 800.0, "an arrow pans rather than turn");
    }

    #[gpui::test]
    fn another_photo_in_its_place_starts_unzoomed(cx: &mut TestAppContext) {
        let shown = Shown::new(&["Dusk"], true);
        let photo_width = shown.width.clone();
        let cx = shown.open(cx);
        press(cx, "+");
        assert_eq!(width(cx), 800.0);
        photo_width.set(300);
        settle(cx);
        cx.run_until_parked();
        assert_eq!(width(cx), 300.0);
    }

    #[gpui::test]
    fn the_pointer_zooms_at_a_point_and_drags(cx: &mut TestAppContext) {
        let shown = Shown::new(&[""], true);
        let open = shown.open.clone();
        let cx = shown.open(cx);
        // A small window, so that a zoomed photo passes its edges.
        cx.simulate_resize(size(px(500.0), px(300.0)));
        let fitted = photo(cx);
        let at = fitted.center() + point(px(60.0), px(20.0));
        double_click(cx, at);
        let zoomed = photo(cx);
        assert_eq!(zoomed.size, size(px(800.0), px(400.0)));
        assert_eq!(zoomed.center(), fitted.center() - point(px(60.0), px(20.0)));

        drag(cx, (250.0, 150.0), (280.0, 160.0));
        assert_eq!(photo(cx).origin, zoomed.origin + point(px(30.0), px(10.0)));
        drag(cx, (100.0, 150.0), (480.0, 150.0));
        assert_eq!(photo(cx).left(), px(0.0), "it stops at its edge");
        assert!(open.get(), "a drag is no click");
        double_click(cx, point(px(250.0), px(150.0)));
        assert_eq!(photo(cx), fitted);
    }

    #[gpui::test]
    fn the_wheel_and_a_pinch_zoom_under_the_pointer(cx: &mut TestAppContext) {
        let cx = Shown::new(&[""], true).open(cx);
        let fitted = photo(cx);
        let position = fitted.center();
        let scroll = |cx: &mut VisualTestContext, y: f32, modifiers: Modifiers| {
            cx.simulate_event(ScrollEvent {
                position,
                delta: ScrollDelta::Pixels(point(px(0.0), px(y))),
                modifiers,
                ..Default::default()
            });
            width(cx)
        };
        assert_eq!(scroll(cx, 50.0, Modifiers::default()), 400.0);
        let zoomed = scroll(cx, 50.0, Modifiers::control());
        assert!((zoomed - 400.0 * 0.5_f32.exp()).abs() < 1.0, "{zoomed}");
        // Its edges are on device pixels.
        let moved = photo(cx).center() - position;
        assert!(moved.x.abs() < px(0.5) && moved.y.abs() < px(0.5));
        assert_eq!(scroll(cx, -500.0, Modifiers::control()), 400.0);

        let pinch = |cx: &mut VisualTestContext, delta: f32, phase: TouchPhase| {
            cx.simulate_event(PinchEvent {
                position,
                delta,
                modifiers: Modifiers::default(),
                phase,
            });
            width(cx)
        };
        pinch(cx, 0.0, TouchPhase::Started);
        let zoomed = [
            pinch(cx, 0.5, TouchPhase::Moved),
            pinch(cx, 0.0, TouchPhase::Ended),
        ];
        assert!(zoomed.iter().all(|w| (w - 600.0).abs() < 1.0), "{zoomed:?}");
        pinch(cx, 0.0, TouchPhase::Started);
        let under = pinch(cx, -0.6, TouchPhase::Moved);
        assert!(under < 400.0, "it gives way past the limit: {under}");
        assert_eq!(pinch(cx, 0.0, TouchPhase::Ended), 400.0, "and comes back");
    }

    #[gpui::test]
    fn without_zoom_the_photo_stays(cx: &mut TestAppContext) {
        let cx = Shown::new(&[""], false).open(cx);
        press(cx, "+");
        let center = photo(cx).center();
        double_click(cx, center);
        assert_eq!(width(cx), 400.0);
    }

    #[gpui::test]
    fn a_long_caption_opens_and_closes(cx: &mut TestAppContext) {
        let cx = Shown::new(&[LONG, "Short"], false).open(cx);
        let buttons = |cx: &mut VisualTestContext| -> BTreeSet<String> {
            shown_buttons(cx).into_iter().collect()
        };
        assert!(buttons(cx).contains("more"));
        click_label(cx, "more");
        assert!(buttons(cx).contains("less"));
        click_label(cx, "less");
        assert!(buttons(cx).contains("more"));
        click_label(cx, "more");
        press_settled(cx, "right");
        // The link had focus, and is gone.
        cx.update(|window, cx| window.simulate_next_frame(cx));
        assert!(!buttons(cx).contains("less"), "a short one has no link");
        press_settled(cx, "left");
        assert!(buttons(cx).contains("more"), "it is closed again");
    }

    #[gpui::test]
    fn content_of_its_own_takes_the_clicks_on_it(cx: &mut TestAppContext) {
        let (open, plays) = (Rc::new(Cell::new(true)), Rc::new(Cell::new(0)));
        let cx = mount_in_root(cx, {
            let (open, plays) = (open.clone(), plays.clone());
            move || {
                let (close, plays) = (open.clone(), plays.clone());
                Lightbox::new("film")
                    .open(open.get())
                    .on_open_change(move |open, _, _| close.set(*open))
                    .has_zoom(true)
                    .media([LightboxMedia::content("A film", move |_, _| {
                        let plays = plays.clone();
                        Button::new("play", "Play")
                            .on_click(move |_, _, _| plays.set(plays.get() + 1))
                            .into_any_element()
                    })])
                    .into_any_element()
            }
        });
        activate(cx);
        settle(cx);
        click_label(cx, "Play");
        assert_eq!((plays.get(), open.get()), (1, true));
        click(cx, 40.0, 300.0);
        assert!(!open.get());
    }

    #[gpui::test]
    fn with_nothing_to_show_it_stays_closed(cx: &mut TestAppContext) {
        let cx = Shown::new(&[], false).open(cx);
        assert_eq!(shown_buttons(cx), ["Open"]);
    }
}

/// A `PowerSearch` at the window's top-left corner that keeps its filters.
mod complex_selector {
    use gpui_asterism::{Button, ComplexSelector};

    use super::*;

    /// The openings and closings it reports, and the pier taken in it.
    #[derive(Clone, Default)]
    struct Seen {
        opened: Rc<RefCell<Vec<bool>>>,
        pier: Rc<Cell<u32>>,
    }

    /// A selector with two piers to take, and a button beside it.
    fn berth<'a>(
        cx: &'a mut TestAppContext,
        seen: &Seen,
        configure: impl Fn(ComplexSelector) -> ComplexSelector + 'static,
    ) -> &'a mut VisualTestContext {
        let seen = seen.clone();
        let cx = mount_in_root(cx, move || {
            let (opened, pier) = (seen.opened.clone(), seen.pier.clone());
            let selector = ComplexSelector::new("berth", "Berth")
                .trigger_label(format!("Pier {}", pier.get()))
                .on_open_change(move |open, _, _| opened.borrow_mut().push(*open))
                .content(move |close, _, _| {
                    div().children([4, 5].map(|number| {
                        let (close, pier) = (close.clone(), pier.clone());
                        Button::new(("pier", number), format!("Take pier {number}")).on_click(
                            move |_, window, cx| {
                                pier.set(number);
                                close(window, cx);
                            },
                        )
                    }))
                });
            div()
                .flex()
                .flex_col()
                .gap_4()
                .w(px(240.0))
                .child(configure(selector))
                .child(Button::new("beside", "Beside"))
                .into_any_element()
        });
        activate(cx);
        cx
    }

    fn settle_popup(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            settle(cx);
        }
    }

    fn trigger_focused(cx: &mut VisualTestContext) -> bool {
        cx.update(|window, _| {
            let triggers = window.find_all_by_role(Role::ComboBox);
            triggers.iter().any(|t| t.focused() == Some(true))
        })
    }

    fn is_open(cx: &mut VisualTestContext) -> bool {
        shown_buttons(cx).contains(&"Take pier 4".to_owned())
    }

    #[gpui::test]
    fn keys_open_it_and_a_choice_closes_it(cx: &mut TestAppContext) {
        let seen = Seen::default();
        let cx = berth(cx, &seen, |selector| selector);
        press_settled(cx, "tab");
        for key in ["down", "enter", "space"] {
            assert!(trigger_focused(cx) && !is_open(cx), "before {key}");
            press_settled(cx, key);
            settle_popup(cx);
            assert_eq!(focused_button(cx).as_deref(), Some("Take pier 4"), "{key}");
            press_settled(cx, "tab");
            assert_eq!(focused_button(cx).as_deref(), Some("Take pier 5"));
            press_settled(cx, "enter");
            settle_popup(cx);
            assert_eq!(seen.pier.take(), 5);
        }
        assert!(trigger_focused(cx) && !is_open(cx));
        assert_eq!(*seen.opened.borrow(), [true, false].repeat(3));
    }

    #[gpui::test]
    fn a_press_anywhere_on_the_box_toggles_it(cx: &mut TestAppContext) {
        let seen = Seen::default();
        let cx = berth(cx, &seen, |selector| selector.label_hidden(true));
        // The padding before the text, and the chevron at the end.
        for x in [4.0, 230.0] {
            click(cx, x, 16.0);
            settle_popup(cx);
            assert!(is_open(cx), "{x}");
            click(cx, x, 16.0);
            settle_popup(cx);
            assert!(!is_open(cx), "{x}");
            assert!(trigger_focused(cx), "{x}");
        }
        assert_eq!(*seen.opened.borrow(), [true, false, true, false]);
    }

    #[gpui::test]
    fn escape_and_a_press_outside_close_it(cx: &mut TestAppContext) {
        let seen = Seen::default();
        let cx = berth(cx, &seen, |selector| selector.label_hidden(true));
        click(cx, 4.0, 16.0);
        settle_popup(cx);
        press_settled(cx, "escape");
        settle_popup(cx);
        assert!(!is_open(cx) && trigger_focused(cx));
        click(cx, 4.0, 16.0);
        settle_popup(cx);
        click(cx, 600.0, 400.0);
        settle_popup(cx);
        assert!(!is_open(cx));
        assert_eq!(*seen.opened.borrow(), [true, false, true, false]);
    }

    #[gpui::test]
    fn a_disabled_one_stays_closed(cx: &mut TestAppContext) {
        let seen = Seen::default();
        let cx = berth(cx, &seen, |selector| {
            selector
                .label_hidden(true)
                .disabled(true)
                .default_open(true)
        });
        settle_popup(cx);
        click(cx, 4.0, 16.0);
        settle_popup(cx);
        assert!(!is_open(cx));
        press_settled(cx, "down");
        press_settled(cx, "enter");
        settle_popup(cx);
        assert!(!is_open(cx));
        assert!(seen.opened.borrow().is_empty());
    }

    #[gpui::test]
    fn the_app_can_hold_it_open(cx: &mut TestAppContext) {
        let seen = Seen::default();
        let cx = berth(cx, &seen, |selector| selector.open(true));
        settle_popup(cx);
        press_settled(cx, "escape");
        settle_popup(cx);
        assert!(is_open(cx));
        assert_eq!(*seen.opened.borrow(), [false]);
    }

    #[gpui::test]
    fn the_trigger_says_what_it_opens(cx: &mut TestAppContext) {
        let cx = berth(cx, &Seen::default(), |selector| {
            selector.required(true).default_open(true)
        });
        settle_popup(cx);
        let trigger = written_node(cx, "Berth");
        assert_eq!(
            trigger.has_popup(),
            Some(gpui::accesskit::HasPopup::Dialog),
            "{trigger:?}"
        );
        assert!(trigger.is_required());
    }
}

mod transfer_list_selector {
    use gpui_asterism::{TransferListCommitBehavior, TransferListOption, TransferListSelector};

    use super::*;

    /// The values applied, and how many times some were reported.
    #[derive(Clone)]
    struct Applied {
        value: Rc<RefCell<Vec<SharedString>>>,
        reports: Rc<Cell<u32>>,
        loading: Rc<Cell<bool>>,
    }

    fn applied(names: &[&'static str]) -> Applied {
        Applied {
            value: Rc::new(RefCell::new(names.iter().map(|&n| n.into()).collect())),
            reports: Rc::default(),
            loading: Rc::default(),
        }
    }

    /// A selector of columns, open, that applies what it reports.
    fn open<'a>(
        cx: &'a mut TestAppContext,
        applied: &Applied,
        behavior: TransferListCommitBehavior,
    ) -> &'a mut VisualTestContext {
        let applied = applied.clone();
        let cx = mount_in_root(cx, move || {
            let kept = applied.clone();
            TransferListSelector::new("columns", "Columns")
                .options([
                    TransferListOption::new("name", "Name"),
                    TransferListOption::new("status", "Status"),
                    TransferListOption::new("owner", "Owner"),
                ])
                .value(applied.value.borrow().clone())
                .commit_behavior(behavior)
                .loading(applied.loading.get())
                .has_clear(true)
                .on_change(move |next, window, _| {
                    *kept.value.borrow_mut() = next.to_vec();
                    kept.reports.set(kept.reports.get() + 1);
                    window.refresh();
                })
                .into_any_element()
        });
        activate(cx);
        press_settled(cx, "tab");
        reopen(cx);
        cx
    }

    fn settle_popup(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            settle(cx);
        }
    }

    fn reopen(cx: &mut VisualTestContext) {
        press_settled(cx, "enter");
        settle_popup(cx);
        assert!(is_open(cx));
    }

    /// Clicks, and lets focus follow the button a transfer takes away.
    fn click_settled(cx: &mut VisualTestContext, label: &str) {
        click_label(cx, label);
        cx.update(|window, cx| window.simulate_next_frame(cx));
        settle_popup(cx);
    }

    fn shows(cx: &mut VisualTestContext, button: &str) -> bool {
        shown_buttons(cx).iter().any(|shown| shown == button)
    }

    fn is_open(cx: &mut VisualTestContext) -> bool {
        shows(cx, "Clear")
    }

    #[gpui::test]
    fn changes_are_reported_as_they_are_made(cx: &mut TestAppContext) {
        let applied = applied(&["name"]);
        let cx = open(cx, &applied, TransferListCommitBehavior::Immediate);
        assert!(!shows(cx, "Apply") && !shows(cx, "Cancel"));
        click_settled(cx, "Add Owner");
        assert_eq!(*applied.value.borrow(), ["name", "owner"]);
        click_settled(cx, "Remove Name");
        assert_eq!(*applied.value.borrow(), ["owner"]);
        assert_eq!(applied.reports.get(), 2);
        assert!(is_open(cx));
    }

    #[gpui::test]
    fn staged_changes_wait_for_apply(cx: &mut TestAppContext) {
        let applied = applied(&["name"]);
        let cx = open(cx, &applied, TransferListCommitBehavior::Staged);
        click_settled(cx, "Add Owner");
        click_settled(cx, "Remove Name");
        assert!(shows(cx, "Remove Owner") && shows(cx, "Add Name"));
        assert_eq!(
            (applied.reports.get(), applied.value.borrow().len()),
            (0, 1)
        );
        click_settled(cx, "Apply");
        assert_eq!(*applied.value.borrow(), ["owner"]);
        assert_eq!(applied.reports.get(), 1);
        assert!(!is_open(cx));
        // Nothing changed since: applying closes it and reports nothing.
        reopen(cx);
        click_settled(cx, "Apply");
        assert_eq!(applied.reports.get(), 1);
        assert!(!is_open(cx));
    }

    #[gpui::test]
    fn cancel_and_escape_drop_staged_changes(cx: &mut TestAppContext) {
        let applied = applied(&["name"]);
        let cx = open(cx, &applied, TransferListCommitBehavior::Staged);
        for escape in [false, true] {
            click_settled(cx, "Add Owner");
            assert!(shows(cx, "Remove Owner"));
            if escape {
                press_settled(cx, "escape");
                settle_popup(cx);
            } else {
                click_settled(cx, "Cancel");
            }
            assert!(!is_open(cx), "escape: {escape}");
            reopen(cx);
            assert!(shows(cx, "Add Owner"), "escape: {escape}");
        }
        assert_eq!(applied.reports.get(), 0);
    }

    #[gpui::test]
    fn values_applied_elsewhere_replace_staged_ones(cx: &mut TestAppContext) {
        let applied = applied(&["name"]);
        let cx = open(cx, &applied, TransferListCommitBehavior::Staged);
        click_settled(cx, "Add Owner");
        *applied.value.borrow_mut() = vec!["status".into()];
        cx.update(|window, _| window.refresh());
        settle_popup(cx);
        assert!(shows(cx, "Remove Status") && shows(cx, "Add Owner"));
    }

    #[gpui::test]
    fn while_loading_its_buttons_keep_focus_and_do_nothing(cx: &mut TestAppContext) {
        let applied = applied(&["name"]);
        let cx = open(cx, &applied, TransferListCommitBehavior::Immediate);
        for _ in 0..10 {
            if focused_button(cx).as_deref() == Some("Add Owner") {
                break;
            }
            press_settled(cx, "tab");
        }
        applied.loading.set(true);
        cx.update(|window, _| window.refresh());
        settle_popup(cx);
        assert_eq!(focused_button(cx).as_deref(), Some("Add Owner"));
        let button = written_node(cx, "Add Owner");
        assert!(button.is_disabled() && button.is_busy());
        press_settled(cx, "enter");
        click_settled(cx, "Clear");
        assert_eq!(applied.reports.get(), 0);
        assert_eq!(*applied.value.borrow(), ["name"]);
    }
}

#[gpui::test]
fn only_a_labeled_icon_is_read_out(cx: &mut TestAppContext) {
    use gpui_asterism::{Icon, IconName};

    let cx = mount(cx, || {
        div()
            .child(Icon::new(IconName::Search))
            .child(Icon::new(IconName::Success).label("done", "Completed"))
            .child(Icon::svg(b"<svg/>").label("logo", "Acme"))
            .into_any_element()
    });
    let names: Vec<_> = nodes_with_role(cx, "Image")
        .iter()
        .map(|aria| aria["label"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    for name in ["Completed", "Acme"] {
        assert!(names.iter().any(|n| n == name), "{names:?}");
    }
}

mod bottom_sheet {
    use gpui_asterism::{
        BottomSheet, BottomSheetHeight, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    };

    use super::*;

    /// What the page and its sheets hold, and what was asked of them.
    #[derive(Clone, Default)]
    struct Page {
        first: Rc<Cell<bool>>,
        second: Rc<Cell<bool>>,
        /// How often the page's button, and the first sheet's, was pressed.
        opened: Rc<Cell<usize>>,
        copied: Rc<Cell<usize>>,
    }

    fn set(
        open: &Rc<Cell<bool>>,
    ) -> impl Fn(&bool, &mut Window, &mut gpui_asterism::App) + 'static {
        let open = open.clone();
        move |next, _, _| open.set(*next)
    }

    /// A window of 1000 by 600: a sheet is 372 tall by default, its top at
    /// 228 and its content 25 below that.
    fn open<'a>(
        cx: &'a mut TestAppContext,
        page: &Page,
        configure: impl Fn(BottomSheet) -> BottomSheet + 'static,
    ) -> &'a mut VisualTestContext {
        let page = page.clone();
        let cx = mount_in_root(cx, move || {
            let Page {
                first,
                second,
                opened,
                copied,
            } = page.clone();
            div()
                .child(Button::new("open", "Open").on_click({
                    let first = first.clone();
                    move |_, _, _| {
                        opened.set(opened.get() + 1);
                        first.set(true);
                    }
                }))
                .child(configure(
                    BottomSheet::new("first", "Share")
                        .open(first.get())
                        .on_open_change(set(&first))
                        .child(Button::new("copy", "Copy").on_click(move |_, _, _| {
                            copied.set(copied.get() + 1);
                        })),
                ))
                .child(
                    BottomSheet::new("second", "Confirm")
                        .open(second.get())
                        .on_open_change(set(&second))
                        .child(Button::new("done", "Done")),
                )
                .into_any_element()
        });
        cx.simulate_resize(gpui_asterism::size(px(1000.0), px(600.0)));
        cx.update(|_, cx| cx.set_reduce_motion(true));
        activate(cx);
        redraw(cx);
        cx
    }

    fn redraw(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            cx.update(|window, _| window.refresh());
            settle(cx);
        }
    }

    /// Where the sheet holding this button starts.
    fn top_of(cx: &mut VisualTestContext, button: &str) -> f32 {
        cx.update(|window, _| f32::from(window.find_by_label(button).bounds().top())) - 25.0
    }

    fn down(cx: &mut VisualTestContext, y: f32) {
        cx.simulate_event(MouseMoveEvent {
            position: point(px(500.0), px(y)),
            ..Default::default()
        });
        cx.simulate_event(MouseDownEvent {
            position: point(px(500.0), px(y)),
            button: MouseButton::Left,
            click_count: 1,
            ..Default::default()
        });
    }

    fn move_to(cx: &mut VisualTestContext, y: f32) {
        cx.simulate_event(MouseMoveEvent {
            position: point(px(500.0), px(y)),
            pressed_button: Some(MouseButton::Left),
            ..Default::default()
        });
        settle(cx);
    }

    fn up(cx: &mut VisualTestContext, y: f32) {
        cx.simulate_event(MouseUpEvent {
            position: point(px(500.0), px(y)),
            button: MouseButton::Left,
            click_count: 1,
            ..Default::default()
        });
        redraw(cx);
    }

    /// Pulls from one height to another and holds still before letting go.
    fn pull(cx: &mut VisualTestContext, from: f32, to: f32) {
        down(cx, from);
        move_to(cx, f32::midpoint(from, to));
        move_to(cx, to);
        wait(cx, 100);
        up(cx, to);
    }

    /// The opacity of each scrim drawn over the whole window.
    fn scrims(cx: &mut VisualTestContext) -> Vec<f32> {
        cx.update(|window, cx| {
            let scale = window.scale_factor();
            let overlay = cx.tokens().color.overlay.hsla();
            window
                .rendered_scene()
                .quads
                .iter()
                .filter(|q| (q.bounds.size.width.0 / scale - 1000.0).abs() < 0.5)
                .filter_map(|q| q.background.as_solid())
                .filter(|color| color.a > 0.0 && color.a <= overlay.a && color.a < 1.0)
                .map(|color| color.a / overlay.a)
                .collect()
        })
    }

    #[gpui::test]
    fn its_purpose_says_what_closes_it(cx: &mut TestAppContext) {
        for (purpose, escape, others) in [
            (DialogPurpose::Info, true, true),
            (DialogPurpose::Form, true, false),
            (DialogPurpose::Required, false, false),
        ] {
            let page = Page::default();
            page.first.set(true);
            let cx = open(cx, &page, move |sheet| sheet.purpose(purpose));
            press(cx, "escape");
            assert_eq!(page.first.get(), !escape, "{purpose:?}: Escape");
            page.first.set(true);
            redraw(cx);
            click(cx, 20.0, 100.0);
            assert_eq!(page.first.get(), !others, "{purpose:?}: the scrim");
            page.first.set(true);
            redraw(cx);
            pull(cx, 240.0, 560.0);
            assert_eq!(page.first.get(), !others, "{purpose:?}: a pull down");
            if !others {
                assert_eq!(top_of(cx, "Copy"), 228.0, "{purpose:?}: back at its height");
            }
            assert_eq!(page.opened.get(), 0);
        }
    }

    #[gpui::test]
    fn it_takes_focus_and_gives_it_back(cx: &mut TestAppContext) {
        let page = Page::default();
        let cx = open(cx, &page, |sheet| sheet);
        press_settled(cx, "tab");
        press_settled(cx, "enter");
        assert!(page.first.get());
        redraw(cx);
        assert_eq!(scrims(cx), [1.0]);
        press_settled(cx, "tab");
        press_settled(cx, "enter");
        assert_eq!(page.copied.get(), 1, "Tab goes to the sheet's own button");
        press_settled(cx, "escape");
        redraw(cx);
        assert!(!page.first.get());
        assert!(scrims(cx).is_empty());
        press_settled(cx, "enter");
        assert_eq!(page.opened.get(), 2);
    }

    #[gpui::test]
    fn a_short_pull_goes_back_and_a_throw_closes(cx: &mut TestAppContext) {
        let page = Page::default();
        page.first.set(true);
        let cx = open(cx, &page, |sheet| sheet);
        assert_eq!(top_of(cx, "Copy"), 228.0);
        down(cx, 240.0);
        move_to(cx, 300.0);
        assert_eq!(top_of(cx, "Copy"), 288.0, "it follows the pointer");
        assert!(scrims(cx)[0] < 1.0, "and the scrim lightens");
        move_to(cx, 140.0);
        assert_eq!(top_of(cx, "Copy"), 193.0, "it resists above its height");
        move_to(cx, 300.0);
        wait(cx, 100);
        up(cx, 300.0);
        assert!(page.first.get());
        assert_eq!(top_of(cx, "Copy"), 228.0);

        down(cx, 240.0);
        for y in [260.0, 280.0, 300.0] {
            wait(cx, 10);
            move_to(cx, y);
        }
        up(cx, 300.0);
        assert!(!page.first.get(), "the same pull, thrown");
    }

    #[gpui::test]
    fn it_rests_at_its_snap_points(cx: &mut TestAppContext) {
        let page = Page::default();
        page.first.set(true);
        let cx = open(cx, &page, |sheet| {
            sheet.height(BottomSheetHeight::Tall).snap_points([0.5])
        });
        assert_eq!(top_of(cx, "Copy"), 48.0, "it opens at its full height");
        pull(cx, 60.0, 280.0);
        assert_eq!(top_of(cx, "Copy"), 300.0);
        let body = cx.update(|window, _| {
            window
                .find_all_by_role(Role::Group)
                .iter()
                .map(|group| f32::from(group.bounds().bottom()))
                .fold(0.0, f32::max)
        });
        assert_eq!(body, 600.0, "its content ends at the window's edge there");
        // Most of the way to the next.
        pull(cx, 310.0, 150.0);
        assert_eq!(top_of(cx, "Copy"), 48.0);
        pull(cx, 60.0, 280.0);
        pull(cx, 310.0, 500.0);
        assert!(!page.first.get(), "past its shortest height it closes");
        page.first.set(true);
        redraw(cx);
        assert_eq!(top_of(cx, "Copy"), 48.0, "and opens at its full height");
    }

    #[gpui::test]
    fn its_content_pulls_it_from_the_top(cx: &mut TestAppContext) {
        let page = Page::default();
        page.first.set(true);
        let cx = open(cx, &page, |sheet| {
            sheet.child(div().id("filler").h(px(900.0)).flex_none())
        });
        // From the empty space under the button.
        down(cx, 400.0);
        move_to(cx, 406.0);
        assert_eq!(top_of(cx, "Copy"), 228.0, "a small move is no pull");
        move_to(cx, 460.0);
        assert_eq!(top_of(cx, "Copy"), 288.0);
        wait(cx, 100);
        up(cx, 460.0);
        assert_eq!(top_of(cx, "Copy"), 228.0);
        // Scrolled, it no longer pulls the sheet.
        cx.simulate_event(ScrollEvent {
            position: point(px(500.0), px(400.0)),
            delta: ScrollDelta::Pixels(point(px(0.0), px(-50.0))),
            ..Default::default()
        });
        wait(cx, 500);
        redraw(cx);
        let scrolled = top_of(cx, "Copy");
        assert!(scrolled < 228.0);
        pull(cx, 400.0, 560.0);
        assert!(page.first.get());
        assert_eq!(top_of(cx, "Copy"), scrolled);
    }

    #[gpui::test]
    fn a_pull_from_a_button_does_not_press_it(cx: &mut TestAppContext) {
        let page = Page::default();
        page.first.set(true);
        let cx = open(cx, &page, |sheet| sheet);
        let (_, y) = center_of_label(cx, "Copy");
        down(cx, y);
        move_to(cx, y + 60.0);
        assert_eq!(top_of(cx, "Copy"), 288.0);
        wait(cx, 100);
        up(cx, y + 60.0);
        assert_eq!(page.copied.get(), 0);
        click_label(cx, "Copy");
        assert_eq!(page.copied.get(), 1, "a click still does");
    }

    #[gpui::test]
    fn a_hugging_one_is_as_tall_as_its_content(cx: &mut TestAppContext) {
        let tall = Rc::new(Cell::new(100.0));
        let page = Page::default();
        page.first.set(true);
        let cx = open(cx, &page, {
            let tall = tall.clone();
            move |sheet| {
                sheet
                    .height(BottomSheetHeight::Hug)
                    .child(div().id("filler").h(px(tall.get())).flex_none())
            }
        });
        let button =
            cx.update(|window, _| f32::from(window.find_by_label("Copy").bounds().size.height));
        // The border, the bar's room, the padding below.
        let height = |filler: f32| 1.0 + 24.0 + button + filler + 16.0;
        assert_eq!(top_of(cx, "Copy"), 600.0 - height(100.0));
        tall.set(200.0);
        redraw(cx);
        assert_eq!(top_of(cx, "Copy"), 600.0 - height(200.0));
        tall.set(2000.0);
        redraw(cx);
        assert_eq!(top_of(cx, "Copy"), 48.0, "up to 92% of the window");
    }

    #[gpui::test]
    fn one_over_another_closes_first(cx: &mut TestAppContext) {
        let page = Page::default();
        let cx = open(cx, &page, |sheet| sheet);
        press_settled(cx, "tab");
        press_settled(cx, "enter");
        redraw(cx);
        press_settled(cx, "tab");
        page.second.set(true);
        redraw(cx);
        assert_eq!(scrims(cx), [1.0], "one scrim for both");
        assert_eq!(top_of(cx, "Copy"), 220.0, "the first one sets back");
        assert_eq!(top_of(cx, "Done"), 228.0);
        press_settled(cx, "tab");
        assert_eq!(focused_button(cx).as_deref(), Some("Done"));
        press_settled(cx, "escape");
        redraw(cx);
        assert!(page.first.get() && !page.second.get());
        assert_eq!(top_of(cx, "Copy"), 228.0);
        assert_eq!(focused_button(cx).as_deref(), Some("Copy"));
        press_settled(cx, "escape");
        assert!(!page.first.get());
    }

    #[gpui::test]
    fn one_takes_the_place_of_another(cx: &mut TestAppContext) {
        let page = Page::default();
        let cx = open(cx, &page, |sheet| sheet);
        press_settled(cx, "tab");
        press_settled(cx, "enter");
        redraw(cx);
        press_settled(cx, "tab");
        cx.update(|_, cx| cx.set_reduce_motion(false));
        page.first.set(false);
        page.second.set(true);
        for _ in 0..4 {
            cx.update(|window, _| window.refresh());
            settle(cx);
            assert_eq!(scrims(cx), [1.0], "the scrim holds");
            wait(cx, 60);
        }
        wait(cx, 1000);
        redraw(cx);
        press_settled(cx, "tab");
        assert_eq!(focused_button(cx).as_deref(), Some("Done"));
        press_settled(cx, "escape");
        wait(cx, 1000);
        redraw(cx);
        assert_eq!(
            focused_button(cx).as_deref(),
            Some("Open"),
            "focus goes back to what opened the first"
        );
    }

    #[gpui::test]
    fn without_a_scrim_the_page_stays_usable(cx: &mut TestAppContext) {
        let page = Page::default();
        let cx = open(cx, &page, |sheet| sheet.has_scrim(false));
        click(cx, 20.0, 16.0);
        redraw(cx);
        assert!(page.first.get() && scrims(cx).is_empty());
        click(cx, 20.0, 16.0);
        assert_eq!(page.opened.get(), 2);
        pull(cx, 240.0, 300.0);
        assert_eq!(top_of(cx, "Copy"), 228.0, "it pulls too");
        press(cx, "escape");
        assert!(!page.first.get(), "Escape from the page");
        page.first.set(true);
        redraw(cx);
        pull(cx, 240.0, 560.0);
        assert!(!page.first.get());
    }

    #[gpui::test]
    fn its_neighbors_stay_put_as_it_opens(cx: &mut TestAppContext) {
        let shown = Rc::new(Cell::new(false));
        let cx = mount_in_root(cx, {
            let shown = shown.clone();
            move || {
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(BottomSheet::new("sheet", "Share").open(shown.get()))
                    .child(Drawer::new("drawer", "Details").open(shown.get()))
                    .child(Button::new("open", "Open"))
                    .into_any_element()
            }
        });
        for open in [false, true] {
            shown.set(open);
            redraw(cx);
            let left = cx.update(|window, _| window.find_by_label("Open").bounds().left());
            assert_eq!(left, px(0.0), "open: {open}");
        }
    }

    #[gpui::test]
    fn focus_goes_where_it_is_told(cx: &mut TestAppContext) {
        let target = cx.update(|cx| cx.focus_handle());
        let page = Page::default();
        page.first.set(true);
        let kept = target.clone();
        let cx = open(cx, &page, move |sheet| sheet.final_focus(&kept));
        press_settled(cx, "escape");
        redraw(cx);
        assert!(cx.update(|window, _| target.is_focused(window)));
    }
}

mod carousel {
    use gpui_asterism::{Carousel, CarouselHandle};

    use super::*;

    const NEXT: &str = "Scroll right";
    const PREVIOUS: &str = "Scroll left";

    /// Five items 100 wide and 4 apart in a row 240 wide: it scrolls 276.
    fn open(
        cx: &mut TestAppContext,
        configure: impl Fn(Carousel) -> Carousel + 'static,
    ) -> &mut VisualTestContext {
        let cx = mount_in_root(cx, move || {
            let items = (0..5).map(|_| div().w(px(100.0)).h(px(60.0)));
            div()
                .w(px(240.0))
                .child(configure(Carousel::new("ports").label("Ports")).children(items))
                .into_any_element()
        });
        cx.update(|_, cx| cx.set_reduce_motion(true));
        activate(cx);
        settle(cx);
        cx
    }

    fn scrolled(cx: &mut VisualTestContext) -> f32 {
        settle(cx);
        cx.update(|window, _| -f32::from(window.find_by_label("Slide 1 of 5").bounds().left()))
    }

    fn wheel(cx: &mut VisualTestContext, delta: (f32, f32), modifiers: Modifiers) {
        cx.simulate_event(ScrollEvent {
            position: point(px(120.0), px(10.0)),
            delta: ScrollDelta::Pixels(point(px(delta.0), px(delta.1))),
            modifiers,
            ..Default::default()
        });
        settle(cx);
    }

    /// Whether the scroll area, not a button in it, has the focus.
    fn row_focused(cx: &mut VisualTestContext) -> bool {
        cx.update(|window, _| window.find_by_label("Ports").focused() == Some(true))
    }

    #[gpui::test]
    fn its_buttons_page_and_go_at_an_edge(cx: &mut TestAppContext) {
        let cx = open(cx, |carousel| carousel);
        assert_eq!(shown_buttons(cx), [NEXT]);
        // The row's width less half an item.
        click_label(cx, NEXT);
        assert_eq!(scrolled(cx), 190.0);
        assert_eq!(shown_buttons(cx).len(), 2);
        click_label(cx, NEXT);
        assert_eq!(scrolled(cx), 276.0);
        assert_eq!(shown_buttons(cx), [PREVIOUS]);
        click_label(cx, PREVIOUS);
        assert_eq!(scrolled(cx), 86.0);
    }

    #[gpui::test]
    fn one_that_fits_has_no_buttons_and_no_tab_stop(cx: &mut TestAppContext) {
        let cx = open(cx, |carousel| carousel.w(px(600.0)).max_w(px(600.0)));
        assert!(shown_buttons(cx).is_empty());
        press_settled(cx, "tab");
        assert!(!row_focused(cx));
    }

    #[gpui::test]
    fn a_looping_one_goes_around(cx: &mut TestAppContext) {
        let cx = open(cx, |carousel| carousel.has_loop(true));
        click_label(cx, PREVIOUS);
        assert_eq!(scrolled(cx), 276.0);
        click_label(cx, NEXT);
        assert_eq!(scrolled(cx), 0.0);
    }

    #[gpui::test]
    fn a_snapping_one_rests_on_an_item(cx: &mut TestAppContext) {
        let cx = open(cx, |carousel| carousel.has_snap(true));
        click_label(cx, NEXT);
        assert_eq!(scrolled(cx), 208.0);
        click_label(cx, PREVIOUS);
        assert_eq!(scrolled(cx), 0.0);
        wheel(cx, (-80.0, 0.0), Modifiers::default());
        assert_eq!(scrolled(cx), 80.0, "it follows the wheel");
        wait(cx, 200);
        assert_eq!(scrolled(cx), 104.0, "then rests on the nearest item");
    }

    #[gpui::test]
    fn its_handle_scrolls_it(cx: &mut TestAppContext) {
        let handle = CarouselHandle::new();
        let kept = handle.clone();
        let cx = open(cx, move |carousel| carousel.handle(&kept));
        let can = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| (handle.can_scroll_prev(cx), handle.can_scroll_next(cx)))
        };
        assert_eq!(can(cx), (false, true));
        cx.update(|window, cx| handle.scroll_to(1, window, cx));
        assert_eq!(scrolled(cx), 104.0);
        assert_eq!(can(cx), (true, true));
        cx.update(|window, cx| handle.scroll_to(99, window, cx));
        assert_eq!(scrolled(cx), 276.0);
        assert_eq!(can(cx), (true, false));
        cx.update(|window, cx| handle.scroll_prev(window, cx));
        assert_eq!(scrolled(cx), 86.0);
        cx.update(|window, cx| handle.scroll_next(window, cx));
        assert_eq!(scrolled(cx), 276.0);
    }

    #[gpui::test]
    fn an_upright_wheel_scrolls_it_with_shift_only(cx: &mut TestAppContext) {
        let cx = open(cx, |carousel| carousel);
        wheel(cx, (0.0, -50.0), Modifiers::default());
        assert_eq!(scrolled(cx), 0.0);
        wheel(cx, (0.0, -50.0), Modifiers::shift());
        assert_eq!(scrolled(cx), 50.0);
        wheel(cx, (-30.0, 0.0), Modifiers::default());
        assert_eq!(scrolled(cx), 80.0);
    }

    #[gpui::test]
    fn keys_scroll_the_focused_row(cx: &mut TestAppContext) {
        let cx = open(cx, |carousel| carousel.has_snap(true));
        press_settled(cx, "tab");
        assert!(row_focused(cx));
        press_settled(cx, "right");
        assert_eq!(scrolled(cx), 104.0);
        press_settled(cx, "end");
        assert_eq!(scrolled(cx), 276.0);
        press_settled(cx, "home");
        assert_eq!(scrolled(cx), 0.0);
    }

    #[gpui::test]
    fn the_row_takes_the_focus_of_a_button_that_goes(cx: &mut TestAppContext) {
        let cx = open(cx, |carousel| carousel);
        press_settled(cx, "tab");
        press_settled(cx, "tab");
        assert_eq!(focused_button(cx).as_deref(), Some(NEXT));
        press_settled(cx, "enter");
        assert_eq!(focused_button(cx).as_deref(), Some(NEXT));
        press_settled(cx, "enter");
        assert_eq!(scrolled(cx), 276.0);
        assert!(row_focused(cx));
    }

    #[gpui::test]
    fn right_to_left_it_starts_at_the_right(cx: &mut TestAppContext) {
        let cx = open(cx, |carousel| carousel);
        cx.update(|window, cx| {
            gpui_asterism::base::LayoutDirection::Rtl.set_global(cx);
            window.refresh();
        });
        settle(cx);
        let right = |cx: &mut VisualTestContext| {
            settle(cx);
            cx.update(|window, _| {
                let row = window.find_by_label("Ports").bounds().right();
                f32::from(window.find_by_label("Slide 1 of 5").bounds().right() - row)
            })
        };
        assert_eq!(right(cx), 0.0);
        let buttons = shown_buttons(cx);
        assert_eq!(buttons.len(), 1);
        let (x, _) = center_of(cx, &buttons[0]);
        wheel(cx, (50.0, 0.0), Modifiers::default());
        assert_eq!(right(cx), 50.0);
        let row = cx.update(|window, _| window.find_by_label("Ports").bounds().center().x);
        assert!(x < f32::from(row), "the button to the rest is on the left");
    }

    #[gpui::test]
    fn screen_readers_hear_a_carousel_and_its_slides(cx: &mut TestAppContext) {
        let cx = open(cx, |carousel| carousel);
        let nodes = written_nodes(cx);
        let described = |label: &str| {
            nodes
                .iter()
                .filter(|node| node.label() == Some(label))
                .find_map(|node| node.role_description().map(str::to_owned))
        };
        assert_eq!(described("Ports").as_deref(), Some("carousel"));
        assert_eq!(described("Slide 2 of 5").as_deref(), Some("slide"));
    }
}

mod transfer_list {
    use gpui_asterism::{TransferList, TransferListOption};

    use super::*;

    type Value = Rc<RefCell<Vec<SharedString>>>;

    fn holding(names: &[&'static str]) -> Value {
        Rc::new(RefCell::new(names.iter().map(|&n| n.into()).collect()))
    }

    /// A list of columns `width` wide that applies what it reports.
    fn open<'a>(
        cx: &'a mut TestAppContext,
        value: &Value,
        width: f32,
        configure: impl Fn(TransferList) -> TransferList + 'static,
    ) -> &'a mut VisualTestContext {
        let value = value.clone();
        let cx = mount_in_root(cx, move || {
            let kept = value.clone();
            let list = TransferList::new("columns", "Columns")
                .options([
                    TransferListOption::new("name", "Name").description("Who it is"),
                    TransferListOption::new("status", "Status"),
                    TransferListOption::new("owner", "Owner").group("People"),
                    TransferListOption::new("id", "Number").transfer_disabled(true),
                ])
                .value(value.borrow().clone())
                .on_change(move |next, window, _| {
                    *kept.borrow_mut() = next.to_vec();
                    window.refresh();
                });
            div().w(px(width)).child(configure(list)).into_any_element()
        });
        activate(cx);
        settle(cx);
        cx
    }

    /// Lets focus follow the button a transfer took away.
    fn next_frame(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.simulate_next_frame(cx));
        settle(cx);
    }

    fn focus(cx: &mut VisualTestContext, name: &str) {
        for _ in 0..20 {
            if focused_button(cx).as_deref() == Some(name) {
                return;
            }
            press_settled(cx, "tab");
        }
        panic!("Tab does not reach {name}");
    }

    #[gpui::test]
    fn options_move_across_and_it_is_said(cx: &mut TestAppContext) {
        let value = holding(&["name"]);
        let cx = open(cx, &value, 720.0, |list| list);
        click_label(cx, "Add Owner");
        assert_eq!(*value.borrow(), ["name", "owner"]);
        assert!(says(cx, "Owner added. 2 items selected."));
        click_label(cx, "Remove Name");
        assert_eq!(*value.borrow(), ["owner"]);
        assert!(says(cx, "Name removed. 1 item selected."));
        assert!(shown_buttons(cx).contains(&"Add Name".to_owned()));
        // An option that stays has a button that does nothing.
        click_label(cx, "Add Number");
        assert_eq!(*value.borrow(), ["owner"]);
    }

    #[gpui::test]
    fn a_change_the_owner_refuses_is_not_said(cx: &mut TestAppContext) {
        let value = holding(&["name"]);
        let cx = open(cx, &value, 720.0, |list| list.on_change(|_, _, _| {}));
        click_label(cx, "Add Owner");
        assert_eq!(*value.borrow(), ["name"]);
        let said = announced(cx);
        assert!(
            !said.iter().any(|(said, _)| said.contains("added")),
            "{said:?}"
        );
    }

    #[gpui::test]
    fn focus_goes_to_the_button_in_its_place(cx: &mut TestAppContext) {
        let value = holding(&["name", "status", "owner"]);
        let cx = open(cx, &value, 720.0, |list| list.has_search(true));
        focus(cx, "Remove Status");
        press_settled(cx, "enter");
        next_frame(cx);
        assert_eq!(*value.borrow(), ["name", "owner"]);
        assert_eq!(focused_button(cx).as_deref(), Some("Remove Owner"));
        // After the last one, the one before it.
        press_settled(cx, "enter");
        next_frame(cx);
        assert_eq!(focused_button(cx).as_deref(), Some("Remove Name"));
        // With none left, the search field, which takes what is typed.
        press_settled(cx, "enter");
        next_frame(cx);
        assert!(value.borrow().is_empty());
        cx.simulate_input("own");
        settle(cx);
        assert!(says(cx, "1 item found."));
    }

    #[gpui::test]
    fn a_search_filters_both_lists(cx: &mut TestAppContext) {
        let value = holding(&["name"]);
        let moves = Rc::new(Cell::new(0));
        let counted = moves.clone();
        let cx = open(cx, &value, 720.0, move |list| {
            let counted = counted.clone();
            list.has_search(true)
                .reorderable(Reorderable::new(move |_, _, _| {
                    counted.set(counted.get() + 1);
                }))
        });
        let handles = |cx: &mut VisualTestContext| {
            shown_buttons(cx)
                .iter()
                .filter(|name| name.starts_with("Reorder"))
                .count()
        };
        assert_eq!(handles(cx), 1);
        press_settled(cx, "tab");
        // A description, a label and a group are all searched.
        for (query, left) in [
            ("who", vec!["Remove Name"]),
            ("STAT", vec!["Add Status"]),
            ("people", vec!["Add Owner"]),
        ] {
            press_settled(cx, "secondary-a");
            cx.simulate_input(query);
            settle(cx);
            let shown = shown_buttons(cx);
            let shown: Vec<_> = shown
                .iter()
                .filter(|name| !name.starts_with("Clear"))
                .collect();
            assert_eq!(shown, left.iter().collect::<Vec<_>>(), "{query}");
        }
        press_settled(cx, "secondary-a");
        cx.simulate_input("zzz");
        settle(cx);
        assert!(says(cx, "No results"));
        assert_eq!(handles(cx), 0);
        assert_eq!(moves.get(), 0);
    }

    #[gpui::test]
    fn all_that_can_move_moves_at_once(cx: &mut TestAppContext) {
        let value = holding(&["gone", "status"]);
        let cx = open(cx, &value, 720.0, |list| {
            list.has_clear(true).has_select_all(true)
        });
        click_label(cx, "Add all");
        assert_eq!(*value.borrow(), ["gone", "status", "name", "owner"]);
        assert!(says(cx, "2 items added."));
        // A value no option has stays, as does an option that cannot move.
        value.borrow_mut().push("id".into());
        cx.update(|window, _| window.refresh());
        settle(cx);
        click_label(cx, "Clear");
        assert_eq!(*value.borrow(), ["gone", "id"]);
        assert!(says(cx, "3 items removed."));
        click_label(cx, "Clear");
        assert_eq!(*value.borrow(), ["gone", "id"]);
    }

    #[gpui::test]
    fn a_reorder_reports_a_place_among_the_values(cx: &mut TestAppContext) {
        let value = holding(&["name", "gone", "status"]);
        let moves = Rc::new(RefCell::new(Vec::new()));
        let kept = moves.clone();
        let cx = open(cx, &value, 720.0, move |list| {
            let kept = kept.clone();
            list.reorderable(Reorderable::new(move |step, _, _| {
                kept.borrow_mut().push((step.key.clone(), step.to));
            }))
        });
        press_settled(cx, "tab");
        press_settled(cx, "tab");
        press_settled(cx, "enter");
        press_settled(cx, "down");
        press_settled(cx, "up");
        assert_eq!(*moves.borrow(), [("name".into(), 2)]);
    }

    #[gpui::test]
    fn a_disabled_list_changes_nothing(cx: &mut TestAppContext) {
        let value = holding(&["name", "status"]);
        let cx = open(cx, &value, 720.0, |list| {
            list.disabled(true)
                .has_clear(true)
                .has_select_all(true)
                .reorderable(Reorderable::new(|_, _, _| panic!("reordered")))
        });
        for name in ["Add Owner", "Remove Name", "Clear", "Add all"] {
            click_label(cx, name);
        }
        assert_eq!(*value.borrow(), ["name", "status"]);
    }

    #[gpui::test]
    fn the_lists_stack_where_there_is_little_width(cx: &mut TestAppContext) {
        let value = holding(&["name"]);
        for (width, apart) in [(640.0, 0.0), (641.0, 320.5)] {
            let cx = open(cx, &value, width, |list| list);
            let ((remove, _), (add, _)) =
                (center_of(cx, "Remove Name"), center_of(cx, "Add Status"));
            assert!(
                (add - remove - apart).abs() <= 1.0,
                "{width}: {remove} {add}"
            );
        }
    }
}

mod power_search {
    use gpui_asterism::{
        PowerSearch, PowerSearchConfig, PowerSearchField, PowerSearchFilter, PowerSearchInput,
        PowerSearchNumbers, PowerSearchOperator, PowerSearchValue,
    };

    use super::*;

    #[derive(Clone, Default)]
    struct Log {
        filters: Rc<RefCell<Vec<PowerSearchFilter>>>,
        changes: Rc<RefCell<Vec<String>>>,
    }

    impl Log {
        fn holding(filters: impl IntoIterator<Item = PowerSearchFilter>) -> Self {
            let log = Self::default();
            log.filters.borrow_mut().extend(filters);
            log
        }

        fn changes(&self) -> Vec<String> {
            self.changes.borrow_mut().drain(..).collect()
        }

        fn value(&self, index: usize) -> PowerSearchValue {
            self.filters.borrow()[index].value.clone()
        }
    }

    fn config() -> PowerSearchConfig {
        let people = || {
            SearchSource::new([
                SearchableItem::new("ada", "Ada"),
                SearchableItem::new("alan", "Alan"),
            ])
        };
        let status = [("open", "Open"), ("done", "Done")];
        PowerSearchConfig::new([
            PowerSearchField::string("title", "Title"),
            PowerSearchField::options("status", "Status", status),
            PowerSearchField::boolean("late", "Late"),
            PowerSearchField::string_list("tags", "Tags"),
            PowerSearchField::date("due", "Due"),
            PowerSearchField::new(
                "team",
                "Team",
                [PowerSearchOperator::new(
                    "is",
                    "is",
                    PowerSearchInput::string_from(people()),
                )],
            ),
            PowerSearchField::new(
                "owner",
                "Owner",
                [PowerSearchOperator::new(
                    "is",
                    "is",
                    PowerSearchInput::entities(people()),
                )],
            ),
            PowerSearchField::new(
                "size",
                "Size",
                [PowerSearchOperator::new(
                    "over",
                    "over",
                    PowerSearchInput::Integer(PowerSearchNumbers::default()),
                )],
            ),
            PowerSearchField::new(
                "all",
                "All of",
                [PowerSearchOperator::new(
                    "and",
                    "match",
                    PowerSearchInput::Nested,
                )],
            ),
        ])
    }

    fn text(field: &str, value: &str) -> PowerSearchFilter {
        let operator = if field == "team" { "is" } else { "contains" };
        PowerSearchFilter::new(
            field.to_owned(),
            operator,
            PowerSearchValue::String(value.to_owned().into()),
        )
    }

    fn open<'a>(
        cx: &'a mut TestAppContext,
        log: &Log,
        configure: impl Fn(PowerSearch) -> PowerSearch + 'static,
    ) -> &'a mut VisualTestContext {
        let log = log.clone();
        let cx = mount_in_root(cx, move || {
            let kept = log.clone();
            let field = PowerSearch::new("search", config())
                .width(px(700.0))
                .filters(log.filters.borrow().clone())
                .on_change(move |change, window, _| {
                    let note = format!("{:?} {}", change.kind, change.index);
                    kept.changes.borrow_mut().push(note);
                    kept.filters.borrow_mut().clone_from(&change.filters);
                    window.refresh();
                });
            div()
                .w(px(700.0))
                .child(configure(field))
                .child(div().h(px(400.0)))
                .child(Button::new("after", "After"))
                .into_any_element()
        });
        activate(cx);
        settle_palette(cx);
        cx
    }

    /// Whether the editor shows.
    fn edits(cx: &mut VisualTestContext) -> bool {
        shown_buttons(cx).iter().any(|name| name == "Cancel")
    }

    fn key(cx: &mut VisualTestContext, name: &str) {
        press(cx, name);
        settle_palette(cx);
    }

    fn click_named(cx: &mut VisualTestContext, name: &str) {
        click_label(cx, name);
        settle_palette(cx);
    }

    fn string(value: &str) -> PowerSearchValue {
        PowerSearchValue::String(value.to_owned().into())
    }

    #[gpui::test]
    fn a_filter_is_added_by_keyboard(cx: &mut TestAppContext) {
        let log = Log::default();
        let cx = open(cx, &log, |search| search);
        key(cx, "tab");
        assert_eq!(commands(cx).len(), 9, "focus lists the fields");
        type_text(cx, "titl");
        assert_eq!(commands(cx)[0], "Title");
        key(cx, "enter");
        assert!(edits(cx));
        assert!(commands(cx).is_empty(), "the list gives way to the editor");
        key(cx, "enter");
        assert!(edits(cx), "Enter waits for a value");
        type_text(cx, "launch");
        key(cx, "enter");
        assert!(!edits(cx));
        assert_eq!(log.changes(), ["Add 0"]);
        assert_eq!(log.value(0), string("launch"));
        // Focus is back on the text, for the next filter.
        type_text(cx, "late");
        key(cx, "down");
        key(cx, "enter");
        assert!(!edits(cx), "an operator that says it all has no editor");
        assert_eq!(log.changes(), ["Add 1"]);
        assert_eq!(log.value(1), PowerSearchValue::Empty);
    }

    #[gpui::test]
    fn escape_closes_the_editor_without_a_change(cx: &mut TestAppContext) {
        let log = Log::holding([text("title", "launch")]);
        let cx = open(cx, &log, |search| search);
        click_named(cx, "Title: contains launch");
        assert!(edits(cx));
        assert!(commands(cx).is_empty());
        type_text(cx, "es");
        key(cx, "escape");
        assert!(!edits(cx));
        assert!(log.changes().is_empty());
        // Focus is on the text of the search.
        type_text(cx, "tag");
        assert_eq!(commands(cx)[0], "Tags");
    }

    #[gpui::test]
    fn focus_passing_through_the_search_opens_no_list(cx: &mut TestAppContext) {
        use gpui::{MouseDownEvent, MouseUpEvent, PlatformInput};

        let log = Log::holding([text("team", "Ada")]);
        let cx = open(cx, &log, |search| search);
        let (x, y) = center_of(cx, "Team: is Ada");
        let position = point(px(x), px(y));
        // Frames come before what the last one left to do, as on a screen.
        cx.update(|window, cx| {
            let down = MouseDownEvent {
                position,
                click_count: 1,
                ..Default::default()
            };
            window.dispatch_event(PlatformInput::MouseDown(down), cx);
            let up = MouseUpEvent {
                position,
                click_count: 1,
                ..Default::default()
            };
            window.dispatch_event(PlatformInput::MouseUp(up), cx);
            for _ in 0..3 {
                window.draw(cx).clear(cx);
                window.simulate_next_frame(cx);
            }
        });
        for _ in 0..6 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert!(commands(cx).is_empty());
        }
        assert!(edits(cx));
    }

    #[gpui::test]
    fn picking_a_value_edits_the_filter_at_once(cx: &mut TestAppContext) {
        let status = PowerSearchValue::Enum("open".into());
        let log = Log::holding([
            PowerSearchFilter::new("status", "is", status),
            text("team", "Ada"),
        ]);
        let cx = open(cx, &log, |search| search);
        click_named(cx, "Status: is Open");
        key(cx, "down");
        key(cx, "down");
        key(cx, "enter");
        assert!(!edits(cx));
        assert_eq!(log.changes(), ["Edit 0"]);
        assert_eq!(log.value(0), PowerSearchValue::Enum("done".into()));

        // The text a source finds, in place of the one held.
        click_named(cx, "Team: is Ada");
        key(cx, "backspace");
        search_for(cx, "al");
        wait(cx, 200);
        settle_palette(cx);
        assert_eq!(commands(cx), ["Alan"]);
        key(cx, "enter");
        assert_eq!(log.changes(), ["Edit 1"]);
        assert_eq!(log.value(1), string("Alan"));
        assert!(!edits(cx));
    }

    #[gpui::test]
    fn a_number_being_typed_can_be_applied(cx: &mut TestAppContext) {
        let log = Log::default();
        let cx = open(cx, &log, |search| search);
        key(cx, "tab");
        type_text(cx, "size");
        key(cx, "enter");
        let apply = |cx: &mut VisualTestContext| {
            click_named(cx, "Apply");
            for _ in 0..2 {
                cx.update(|window, cx| window.simulate_next_frame(cx));
                settle_palette(cx);
            }
        };
        apply(cx);
        assert!(edits(cx) && log.changes().is_empty(), "nothing is typed");
        // Past the field and its operator.
        for _ in 0..3 {
            key(cx, "tab");
        }
        type_text(cx, "15");
        apply(cx);
        assert_eq!(log.changes(), ["Add 0"]);
        assert_eq!(log.value(0), PowerSearchValue::Integer(15));
        assert!(!edits(cx));
    }

    #[gpui::test]
    fn enter_on_a_deleted_number_saves_nothing(cx: &mut TestAppContext) {
        let held = PowerSearchFilter::new("size", "over", PowerSearchValue::Integer(15));
        let log = Log::holding([held]);
        let cx = open(cx, &log, |search| search);
        click_named(cx, "Size: over 15");
        key(cx, "secondary-a");
        key(cx, "backspace");
        key(cx, "enter");
        assert!(edits(cx) && log.changes().is_empty());
        type_text(cx, "20");
        key(cx, "enter");
        assert_eq!(log.changes(), ["Edit 0"]);
        assert_eq!(log.value(0), PowerSearchValue::Integer(20));
        assert!(!edits(cx));
    }

    #[gpui::test]
    fn several_values_wait_for_apply(cx: &mut TestAppContext) {
        let log = Log::default();
        let cx = open(cx, &log, |search| search);
        key(cx, "tab");
        type_text(cx, "tags");
        key(cx, "enter");
        type_text(cx, "web");
        key(cx, "enter");
        assert!(edits(cx), "Enter keeps the text as a tag");
        type_text(cx, "docs");
        key(cx, "enter");
        assert!(log.changes().is_empty());
        key(cx, "enter");
        assert!(!edits(cx), "without a text, Enter applies");
        assert_eq!(log.changes(), ["Add 0"]);
        let tags = PowerSearchValue::StringList(vec!["web".into(), "docs".into()]);
        assert_eq!(log.value(0), tags);
    }

    #[gpui::test]
    fn a_date_no_calendar_has_is_not_applied(cx: &mut TestAppContext) {
        let day = Date::constant(2026, 3, 5);
        let filter = PowerSearchFilter::new("due", "after", PowerSearchValue::Date(day));
        let log = Log::holding([filter]);
        let cx = open(cx, &log, |search| search);
        click_named(cx, "Due: is after Mar 5, 2026");
        key(cx, "tab");
        key(cx, "secondary-a");
        type_text(cx, "2/30/2026");
        key(cx, "enter");
        assert!(edits(cx), "{:?}", log.changes());
        assert!(log.changes().is_empty());
        key(cx, "secondary-a");
        type_text(cx, "4/6/2026");
        key(cx, "enter");
        assert_eq!(log.changes(), ["Edit 0"]);
        let day = Date::constant(2026, 4, 6);
        assert_eq!(log.value(0), PowerSearchValue::Date(day));
    }

    #[gpui::test]
    fn a_group_holds_filters_of_its_own(cx: &mut TestAppContext) {
        let held = PowerSearchValue::Nested(vec![text("title", "launch")]);
        let log = Log::holding([PowerSearchFilter::new("all", "and", held)]);
        let cx = open(cx, &log, |search| search);
        click_named(cx, "All of: match 1 filter");
        assert!(edits(cx));
        let add = cx.update(|window, _| {
            let buttons = window.find_all_by_role(Role::Button);
            let mut named = buttons.iter().filter(|b| b.label() == Some("+ Add filter"));
            named.next().unwrap().bounds().center()
        });
        click(cx, add.x.into(), add.y.into());
        settle_palette(cx);
        click_named(cx, "Apply");
        assert!(edits(cx), "the new filter has no value yet");
        assert!(log.changes().is_empty());
        let mut remove = shown_buttons(cx);
        remove.retain(|name| name.starts_with("Remove"));
        assert_eq!(remove.len(), 3, "{remove:?}");
    }

    #[gpui::test]
    fn a_press_outside_closes_the_editor(cx: &mut TestAppContext) {
        let log = Log::holding([text("title", "launch")]);
        let cx = open(cx, &log, |search| search);
        click_named(cx, "Title: contains launch");
        // The menu of the operator is a layer of its own.
        let (x, y) = center_of(cx, "Apply");
        click_named(cx, "Operator");
        for _ in 0..6 {
            key(cx, "down");
        }
        key(cx, "enter");
        assert!(edits(cx));
        click(cx, x, y);
        settle_palette(cx);
        assert_eq!(log.changes(), ["Edit 0"], "the text outlives the operator");
        assert_eq!(log.filters.borrow()[0].operator.as_ref(), "is");
        click_named(cx, "Title: is launch");
        assert!(edits(cx));
        click(cx, 690.0, 380.0);
        settle_palette(cx);
        assert!(!edits(cx));
        assert!(log.changes().is_empty());
    }

    #[gpui::test]
    fn a_typed_value_finds_its_filter(cx: &mut TestAppContext) {
        let log = Log::default();
        let cx = open(cx, &log, |search| search);
        key(cx, "tab");
        type_text(cx, "status done");
        assert_eq!(commands(cx)[0], "Status is Done");
        key(cx, "enter");
        assert_eq!(log.changes(), ["Add 0"]);
        assert_eq!(log.value(0), PowerSearchValue::Enum("done".into()));
        assert!(!edits(cx));
    }

    #[gpui::test]
    fn a_locked_filter_stays(cx: &mut TestAppContext) {
        let log = Log::holding([
            text("title", "launch"),
            text("title", "site").read_only(true),
        ]);
        let cx = open(cx, &log, |search| search);
        key(cx, "tab");
        key(cx, "tab");
        type_text(cx, "x");
        key(cx, "backspace");
        key(cx, "backspace");
        assert!(
            log.filters
                .borrow()
                .iter()
                .any(|filter| filter.is_read_only)
        );
        click_named(cx, "Clear all");
        assert_eq!(log.filters.borrow().len(), 1);
        assert!(log.filters.borrow()[0].is_read_only);
        let buttons = shown_buttons(cx);
        assert_eq!(buttons, ["After"], "it can be neither edited nor removed");
    }

    #[gpui::test]
    fn a_new_count_is_announced(cx: &mut TestAppContext) {
        let count = Rc::new(Cell::new(12_usize));
        let shown = count.clone();
        let log = Log::default();
        let cx = open(cx, &log, move |search| search.result_count(shown.get()));
        assert!(!says(cx, "12 results"), "not as it first shows");
        count.set(1);
        cx.update(|window, _| window.refresh());
        settle_palette(cx);
        assert!(says(cx, "1 result"));
    }

    #[gpui::test]
    fn a_token_opens_the_editor_of_its_filter(cx: &mut TestAppContext) {
        let log = Log::holding([text("title", "launch"), text("team", "Ada")]);
        let cx = open(cx, &log, |search| search);
        click_named(cx, "Title: contains launch");
        type_text(cx, "es");
        click_named(cx, "Apply");
        assert!(!edits(cx));
        assert_eq!(log.changes(), ["Edit 0"]);
        assert_eq!(log.value(0), string("launches"));
        click_named(cx, "Team: is Ada");
        assert!(edits(cx));
        assert!(commands(cx).is_empty(), "the search lists nothing under it");
        click_named(cx, "Delete");
        assert_eq!(log.changes(), ["Remove 1"]);
        assert!(!edits(cx));
    }
}
