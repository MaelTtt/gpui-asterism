//! An app's own theme, as `cargo xtask theme` generates it from the
//! `custom_theme` example's `acmeTheme.ts`.

use gpui_asterism::{
    ActiveTheme as _, AsterismStyled as _, Button, ButtonVariant, Calendar, ColorExt as _, Context,
    Date, DateInput, DateRange, DateRangeInput, DateRangePreset, DateTimeInput, IntoElement,
    Modifiers, ParentElement as _, Render, Styled as _, TestAppContext, Theme, TimeInput,
    VisualTestContext, Window, div, px,
    test::TestQueryExt as _,
    tokens::{Color, Component, Mode, Property, themes},
};

#[path = "../examples/custom_theme/acme_theme.rs"]
mod acme_theme;

use acme_theme::ACME;

/// The expected values are what Chrome computes for `acmeTheme.ts` in
/// Astryx web's `<Theme>`.
#[test]
fn a_custom_theme_has_the_values_astryx_web_paints() {
    for (mode, accent, muted, body, border) in [
        (
            Mode::Light,
            0x7131_E3FF,
            0x7131_E333,
            0xFAF7_FFFF,
            0x958E_9BFF,
        ),
        (
            Mode::Dark,
            0xDAB8_FFFF,
            0xDAB8_FF40,
            0x120C_1DFF,
            0x6C66_72FF,
        ),
    ] {
        let t = ACME.tokens(mode);
        // The one accent the theme sets reaches every token made from it,
        // over the values neutral gives them.
        assert_eq!(t.color.accent, Color::rgba(accent));
        assert_eq!(t.color.text_accent, Color::rgba(accent));
        assert_eq!(t.color.icon_accent, Color::rgba(accent));
        assert_eq!(t.focus.outline_color, Color::rgba(accent));
        assert_eq!(t.color.accent_muted, Color::rgba(muted));
        // A pair of values, and a reference to another token.
        assert_eq!(t.color.background_body, Color::rgba(body));
        assert_eq!(t.color.border_control, Color::rgba(border));
        assert_eq!((t.radius.inner, t.radius.container), (6.0, 18.0));
        // What the theme leaves alone is neutral's.
        let neutral = themes::NEUTRAL.tokens(mode);
        assert_eq!(t.font.family.body, neutral.font.family.body);
        assert_eq!(t.space, neutral.space);

        let secondary = t.component(Component::Button, &[("variant", "secondary")]);
        assert_eq!(
            secondary
                .state(":hover")
                .color(Property::BackgroundColor, Color::rgba(0)),
            Some(Color::rgba(muted))
        );
        let card = t
            .component(Component::Card, &[("variant", "muted")])
            .scoped_tokens(t)
            .expect("the theme colors text in muted cards");
        assert_eq!(card.color.text_primary, Color::rgba(accent));
    }
    assert_eq!(ACME.icons, themes::NEUTRAL.icons);
}

struct Save;

impl Render for Save {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size(px(300.0))
            .asterism_page(cx)
            // Away from the pointer, which starts in the corner.
            .p(px(50.0))
            .child(Button::new("save", "Save").variant(ButtonVariant::Primary))
    }
}

/// Today is the 15th; the 20th is the first day picked of a range and the
/// pointer is on the 22nd.
struct Stay;

impl Render for Stay {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size(px(400.0))
            .asterism_page(cx)
            .child(Calendar::new("stay").value(None::<DateRange>))
    }
}

#[gpui_kit::test]
fn a_calendar_draws_every_part_a_custom_theme_restyles(cx: &mut TestAppContext) {
    let noon = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_768_478_400);
    cx.update(gpui_asterism::init);
    cx.update(|cx| {
        gpui_asterism::clock::set_now(cx, Some(noon));
        Theme::set_theme(&ACME, cx);
    });
    let (_, cx) = cx.add_window_view(|_, _| Stay);
    let mut at = |label: &str| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.find_by_label(label).bounds().center()
        })
    };
    let (first, second) = (
        at("Tuesday, January 20, 2026"),
        at("Thursday, January 22, 2026"),
    );
    cx.simulate_click(first, Modifiers::default());
    cx.simulate_mouse_move(second, None, Modifiers::default());
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let painted = |color: u32| {
            let color = gpui_asterism::Background::from(Color::rgba(color).hsla());
            window
                .rendered_scene()
                .quads
                .iter()
                .filter(|quad| quad.background == color)
                .map(|quad| quad.corner_radii.top_left.0 / window.scale_factor())
                // GPUI may paint a rounded box in strips, some of them square.
                .reduce(f32::max)
        };
        assert!(painted(0x0102_03ff).is_some(), "the calendar");
        assert_eq!(painted(0x0405_06ff), Some(3.0), "today");
        assert_eq!(painted(0x0708_09ff), Some(3.0), "the first day picked");
        assert!(painted(0x0a0b_0cff).is_some(), "the next month button");
        assert!(painted(0x0d0e_0fff).is_some(), "the range's start");
        assert!(painted(0x1011_12ff).is_some(), "the preview's end");
    });
}

struct Due;

impl Render for Due {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size(px(300.0))
            .asterism_page(cx)
            // Away from the pointer, which starts in the corner.
            .p(px(50.0))
            .child(DateInput::new("due", "Due date"))
    }
}

#[gpui_kit::test]
fn a_date_input_draws_every_part_a_custom_theme_restyles(cx: &mut TestAppContext) {
    cx.update(gpui_asterism::init);
    cx.update(|cx| Theme::set_theme(&ACME, cx));
    let (_, cx) = cx.add_window_view(|_, _| Due);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scene = window.rendered_scene();
        let border = Color::rgba(0x1314_15ff).hsla();
        assert!(
            scene.quads.iter().any(|quad| quad.border_color == border),
            "the field's border"
        );
        let icon = gpui_asterism::Background::from(Color::rgba(0x1617_18ff).hsla());
        assert!(
            scene.paths.iter().any(|path| {
                let (mut paints, mut curves, mut tiles) = (Vec::new(), Vec::new(), Vec::new());
                path.append_to(&mut paints, &mut curves, &mut tiles);
                paints.iter().any(|paint| paint.color == icon)
            }),
            "the calendar icon"
        );
    });
}

/// The first preset is the range in the field, and the second is too long.
struct Trip;

impl Render for Trip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let june = |start, end| {
            let day = |day| Date::constant(2026, 6, day);
            DateRange::new(day(start), day(end))
        };
        div()
            .size_full()
            .asterism_page(cx)
            // Away from the pointer, which starts in the corner.
            .p(px(50.0))
            .child(
                DateRangeInput::new("trip", "Trip")
                    .value(june(8, 12))
                    .max_range_span(14)
                    .presets([
                        DateRangePreset::new("Second week", june(8, 12)),
                        DateRangePreset::new("All of June", june(1, 30)),
                    ]),
            )
    }
}

#[gpui_kit::test]
fn a_date_range_input_draws_every_part_a_custom_theme_restyles(cx: &mut TestAppContext) {
    cx.update(gpui_asterism::init);
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        Theme::set_theme(&ACME, cx);
    });
    let (_, cx) = cx.add_window_view(|_, _| Trip);
    let toggle = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.find_by_label("Open calendar").bounds().center()
    });
    cx.simulate_click(toggle, Modifiers::default());
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scene = window.rendered_scene();
        let border = Color::rgba(0x191A_1BFF).hsla();
        assert!(
            scene.quads.iter().any(|quad| quad.border_color == border),
            "the field's border"
        );
        let fill = |color: u32| gpui_asterism::Background::from(Color::rgba(color).hsla());
        for (part, color) in [
            ("the presets", 0x1F20_21FF),
            ("the preset in the field", 0x2223_24FF),
            ("the preset that is too long", 0x2526_27FF),
        ] {
            let color = fill(color);
            assert!(
                scene.quads.iter().any(|quad| quad.background == color),
                "{part}"
            );
        }
        let icon = fill(0x1C1D_1EFF);
        assert!(
            scene.paths.iter().any(|path| {
                let (mut paints, mut curves, mut tiles) = (Vec::new(), Vec::new(), Vec::new());
                path.append_to(&mut paints, &mut curves, &mut tiles);
                paints.iter().any(|paint| paint.color == icon)
            }),
            "the calendar icon while the calendar is open"
        );
    });
}

struct Opening;

impl Render for Opening {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size(px(300.0))
            .asterism_page(cx)
            // Away from the pointer, which starts in the corner.
            .p(px(50.0))
            .child(TimeInput::new("opening", "Opening time"))
    }
}

#[gpui_kit::test]
fn a_time_input_draws_the_border_a_custom_theme_gives_it(cx: &mut TestAppContext) {
    cx.update(gpui_asterism::init);
    cx.update(|cx| Theme::set_theme(&ACME, cx));
    let (_, cx) = cx.add_window_view(|_, _| Opening);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let border = Color::rgba(0x2829_2AFF).hsla();
        let quads = &window.rendered_scene().quads;
        assert!(quads.iter().any(|quad| quad.border_color == border));
    });
}

struct Meeting;

impl Render for Meeting {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size_full()
            .asterism_page(cx)
            // Away from the pointer, which starts in the corner.
            .p(px(50.0))
            .child(DateTimeInput::new("meeting", "Meeting").time_option_interval(60))
    }
}

#[gpui_kit::test]
fn a_date_time_input_draws_every_part_a_custom_theme_restyles(cx: &mut TestAppContext) {
    cx.update(gpui_asterism::init);
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        Theme::set_theme(&ACME, cx);
    });
    let (_, cx) = cx.add_window_view(|_, _| Meeting);
    let check = |cx: &mut VisualTestContext, fills: &[(&str, u32)], icons: &[(&str, u32)]| {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scene = window.rendered_scene();
            for (part, color) in [("date", 0x2E2F_30FF), ("time", 0x3132_33FF)] {
                let border = Color::rgba(color).hsla();
                assert!(
                    scene.quads.iter().any(|quad| quad.border_color == border),
                    "the {part}'s border"
                );
            }
            let fill = |color: u32| gpui_asterism::Background::from(Color::rgba(color).hsla());
            for (part, color) in fills {
                let color = fill(*color);
                assert!(
                    scene.quads.iter().any(|quad| quad.background == color),
                    "{part}"
                );
            }
            for (part, color) in icons {
                let color = fill(*color);
                assert!(
                    scene.paths.iter().any(|path| {
                        let (mut paints, mut curves, mut tiles) =
                            (Vec::new(), Vec::new(), Vec::new());
                        path.append_to(&mut paints, &mut curves, &mut tiles);
                        paints.iter().any(|paint| paint.color == color)
                    }),
                    "{part}"
                );
            }
        });
    };
    let (row, clock) = (("the row", 0x2B2C_2DFF), ("the clock icon", 0x3A3B_3CFF));
    check(cx, &[row], &[clock, ("the calendar icon", 0x3435_36FF)]);

    let at = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| window.find_by_label(label).bounds().center())
    };
    let toggle = at(cx, "Open calendar");
    cx.simulate_click(toggle, Modifiers::default());
    check(
        cx,
        &[row],
        &[clock, ("the open calendar's icon", 0x3738_39FF)],
    );

    cx.simulate_keystrokes("escape");
    let time = at(cx, "Meeting time");
    cx.simulate_click(time, Modifiers::default());
    check(
        cx,
        &[
            row,
            ("the list of times", 0x3D3E_3FFF),
            ("a time in the list", 0x4041_42FF),
        ],
        &[clock],
    );
}

#[gpui_kit::test]
fn components_draw_with_a_custom_theme(cx: &mut TestAppContext) {
    cx.update(gpui_asterism::init);
    let (_, cx) = cx.add_window_view(|_, _| Save);
    cx.update(|window, cx| {
        Theme::set_theme(&ACME, cx);
        for mode in Mode::ALL {
            Theme::set_mode(mode, cx);
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            let accent = cx.tokens().color.accent;
            assert_eq!(accent, ACME.tokens(mode).color.accent);
            let radius = window
                .rendered_scene()
                .quads
                .iter()
                .filter(|q| q.background == accent.hsla().into())
                .map(|q| q.corner_radii.top_left.0 / scale)
                .reduce(f32::max)
                .expect("a button filled with the accent");
            // Neutral's buttons are not pills; this theme's are.
            assert_eq!(radius, cx.tokens().size.element_md / 2.0);
        }
    });
}
