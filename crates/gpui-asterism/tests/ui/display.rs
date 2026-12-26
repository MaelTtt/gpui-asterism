//! Components that show something: status, progress, times, tokens, thumbnails.

use std::{cell::Cell, rc::Rc, time::Duration};

use gpui_asterism::{
    ActiveTheme as _, AnyElement, Avatar, AvatarSize, AvatarStatusDot, AvatarStatusDotVariant,
    Button, ColorExt as _, CommentPin, CommentUser, InteractiveElement as _, IntoElement,
    MetadataList, MetadataListItem, NavIcon, Overlay, OverlayShowOn, ParentElement as _,
    ProgressBar, ScrollHandle, Skeleton, Spinner, StatefulInteractiveElement as _, StatusDot,
    StatusDotVariant, Styled as _, TestAppContext, Text, Theme, Thumbnail, ThumbnailShowRemoveOn,
    Timer, TimerFormat, Timestamp, TimestampFormat, TimestampTooltipEntry, TimestampTooltipFormat,
    Token, VisualTestContext, div, point, px, test::TestQueryExt as _, tokens::themes,
};

use crate::common::*;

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
