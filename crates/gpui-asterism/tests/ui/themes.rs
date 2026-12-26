//! Themes, modes and translations.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui_asterism::{
    ActiveTheme as _, AnyElement, Badge, BadgeVariant, Banner, BannerStatus, Button, ButtonVariant,
    Card, CardVariant, Checkbox, ColorExt as _, ColumnWidth, ControlSize, Divider, DividerVariant,
    Elevation, Heading, IconButton, InputStatus, IntoElement, ItemAlign, Kbd, Layout,
    LayoutContent, LayoutFooter, LayoutHeader, LayoutPanel, List, ListItem, ListStyle, NumberInput,
    ParentElement as _, Popover, ProgressBar, ProgressBarVariant, RadioList, RadioListItem,
    SegmentedControl, SegmentedControlItem, SideNav, SideNavHeading, SideNavItem, SideNavSection,
    Slider, SliderMark, SliderValueDisplay, Spinner, SpinnerShade, SpinnerSize, Styled as _,
    Switch, Tab, TabList, Table, TableCell, TableColumn, TableRow, TableRowStatus, TableSortEntry,
    TestAppContext, Text, TextArea, TextInput, TextRole, Theme, VisualTestContext, div, px, tokens,
    tokens::Color, tokens::Mode, tokens::TokenValue, tokens::custom::ThemeBuilder, tokens::themes,
};

use crate::common::*;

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
