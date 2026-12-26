//! How long one frame takes, for what people do most in an app: scroll, type,
//! move the pointer, switch the theme. Each iteration sends one input the way
//! the platform does and draws the frame it asks for.
//!
//! `cargo xtask bench` runs it; `docs/performance.md` says how to read
//! it.
//!
//! Frames are drawn as fast as they can be, without a display, so this
//! measures the work in a frame and not when it reaches the screen.

use std::{
    cell::Cell,
    collections::HashSet,
    time::{Duration, Instant},
};

use gallery::{Gallery, Page};
use gpui::{
    AppContext as _, BenchAppContext, BenchWindowContext, Context, Entity, InputEvent,
    InteractiveElement as _, IntoElement, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, Render, ScrollDelta, ScrollEvent,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, point,
    px, size,
};
use gpui_asterism::{
    ActiveTheme as _, Button, ButtonVariant, ChatComposer, ChatLayout, ChatMessage,
    ChatMessageBubble, ChatMessageList, ChatMessageSender, Checkbox, CodeBlock, ContainScroll as _,
    FormLayout, List, ListItem, Markdown, Spinner, Table, TableColumn, TableRow, TextArea,
    TextInput, Theme,
    components::hold_timed_animations,
    tokens::{Mode, themes},
};
use gpui_kit::base::{ReduceMotionPreference, Root, set_reduce_motion_preference};

/// The gallery's window size.
const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 860.0;

/// What a touchpad swipe moves in a frame.
const SWIPE: f32 = 40.0;

/// Opens a window on `build`'s view, as [`gpui_asterism::open_window`] does, and
/// draws it until it settles.
fn open<'a, 'm, V: Render>(
    cx: &mut BenchAppContext<'a, 'm>,
    build: impl FnOnce(&mut Context<'_, V>) -> V,
) -> (BenchWindowContext<'a, 'm>, Entity<V>) {
    let scenario = cx.benchmark_name().expect("a scenario");
    PASSES.set(match PASSES.get() {
        (running, pass) if running == scenario => (running, pass + 1),
        _ => (scenario, 0),
    });
    cx.update(|cx| {
        gpui_asterism::init(cx);
        Theme::set_theme(&themes::DEFAULT, cx);
        Theme::set_mode(Mode::Light, cx);
    });
    let mut window = cx.add_empty_window();
    window.simulate_resize(size(px(WIDTH), px(HEIGHT)));
    let view = window.update(|window, cx| {
        let view = cx.new(build);
        let content = view.clone();
        window.replace_root(cx, |window, cx| Root::new(content, window, cx));
        view
    });
    // The first frames measure what the later ones place.
    for _ in 0..5 {
        window.update(|window, _| window.refresh());
        cx.run_until_idle();
    }
    let glyphs = window.update(|window, _| {
        let scene = window.rendered_scene();
        scene.monochrome_sprites.len() + scene.subpixel_sprites.len()
    });
    assert!(glyphs > 50, "the window shows no text ({glyphs} glyphs)");
    (window, view)
}

fn send(window: &mut BenchWindowContext<'_, '_>, event: impl InputEvent) {
    window.update(|window, cx| {
        window.dispatch_event(event.to_platform_input(), cx);
    });
}

fn scroll_by(delta: ScrollDelta) -> ScrollEvent {
    ScrollEvent {
        position: point(px(WIDTH * 0.6), px(HEIGHT * 0.6)),
        delta,
        ..Default::default()
    }
}

/// Measures the frames `step` asks for.
///
/// Criterion fits as many frames as it can in the time it is given, so on a
/// faster machine a swipe gets further down a page, where a frame builds more
/// or less than at the top. A timing puts up with that. `cargo xtask bench`
/// counts allocations over one frame a pass instead, the same ones on every
/// machine: each pass draws a few first, one more than the pass before, and
/// has its scroll start at a place of its own (`start_apart`).
fn frames<'a, 'm>(
    window: &mut BenchWindowContext<'a, 'm>,
    step: impl FnMut(&mut BenchWindowContext<'a, 'm>),
) {
    if counted_pass().is_some() {
        window.update(|_, cx| hold_timed_animations(cx));
    }
    frames_settled(window, |window| window.run_until_idle(), step);
}

/// [`frames`], where `settle` draws each of the frames before the counted one.
fn frames_settled<'a, 'm>(
    window: &mut BenchWindowContext<'a, 'm>,
    settle: impl Fn(&mut BenchWindowContext<'a, 'm>),
    mut step: impl FnMut(&mut BenchWindowContext<'a, 'm>),
) {
    const SETTLE: usize = 8;
    if let Some(pass) = counted_pass() {
        for _ in 0..SETTLE + pass {
            step(window);
            settle(window);
        }
    }
    window.bench_window(step);
    // The scenario ends by waiting for the window to go idle, which one with
    // a skeleton pulsing never does on a machine that takes longer to draw a
    // frame than the pulse takes to ask for the next.
    window.update(|_, cx| set_reduce_motion_preference(ReduceMotionPreference::Reduce, cx));
}

/// Draws one frame. Unlike `run_until_idle`, it returns even when the window
/// asks for frames faster than they can be drawn.
fn draw_frame(window: &mut BenchWindowContext<'_, '_>) {
    // `run_until` waits for work when there is none: this gives it some.
    window.update(|window, _| window.refresh());
    // It asks before and after polling a task, then draws and asks again.
    let mut asked = 0;
    window.app_context().run_until(|| {
        asked += 1;
        (asked > 2).then_some(())
    });
}

thread_local! {
    /// The scenario running, and how many times it has started.
    static PASSES: Cell<(&'static str, usize)> = const { Cell::new(("", 0)) };
}

/// Which pass over its scenario this is, when counting allocations.
fn counted_pass() -> Option<usize> {
    std::env::var_os("BENCH_MEASUREMENT")
        .is_some_and(|measured| measured == "foreground-allocations")
        .then(|| PASSES.get().1)
}

/// Scrolls `handle`'s container to this pass's place when counting: together
/// the passes cover all of it evenly.
fn start_apart(handle: &ScrollHandle) {
    const GOLDEN_RATIO: f32 = 0.618_034;
    if let Some(pass) = counted_pass() {
        let place = (pass as f32 * GOLDEN_RATIO).fract();
        handle.set_offset(point(px(0.0), -handle.max_offset().y * place));
    }
}

/// Swipes `handle`'s container to its end and back, a frame at a time.
fn swipe(window: &mut BenchWindowContext<'_, '_>, handle: &ScrollHandle) {
    let max = f32::from(handle.max_offset().y);
    assert!(max > SWIPE * 4.0, "the content scrolls ({max}px)");
    start_apart(handle);
    // A slow frame would pass for the fingers lifting, and the content would
    // coast: which frames are counted would depend on the machine.
    window.update(|_, cx| cx.set_reduce_motion(true));
    let mut direction = -1.0;
    let mut moved = 0.0_f32;
    frames(window, |window| {
        let before = f32::from(handle.offset().y);
        if before <= -max + 0.5 {
            direction = 1.0;
        } else if before >= -0.5 {
            direction = -1.0;
        }
        send(
            window,
            scroll_by(ScrollDelta::Pixels(point(px(0.0), px(SWIPE * direction)))),
        );
        moved = moved.max((f32::from(handle.offset().y) - before).abs());
    });
    assert!(moved > SWIPE * 0.9, "the swipe scrolled ({moved}px)");
}

fn gallery<'a, 'm>(
    page: &str,
    cx: &mut BenchAppContext<'a, 'm>,
) -> (BenchWindowContext<'a, 'm>, ScrollHandle) {
    let page = Page::parse(page).expect("a gallery page");
    let (window, gallery) = open(cx, |_| Gallery::new().with_page(page));
    let handle = cx.read(|cx| gallery.read(cx).scroll().clone());
    (window, handle)
}

/// The library's overview: a live preview of every component.
#[gpui::bench]
fn overview_swipe(cx: &mut BenchAppContext<'_, '_>) {
    let (mut window, handle) = gallery("components", cx);
    swipe(&mut window, &handle);
}

/// One component's page, whose example is the largest.
#[gpui::bench]
fn table_page_swipe(cx: &mut BenchAppContext<'_, '_>) {
    let (mut window, handle) = gallery("components/Table", cx);
    swipe(&mut window, &handle);
}

/// The overview under a mouse wheel: a step every few frames, gliding.
#[gpui::bench]
fn overview_wheel(cx: &mut BenchAppContext<'_, '_>) {
    let (mut window, handle) = gallery("components", cx);
    start_apart(&handle);
    let mut frame = 0_usize;
    let mut lowest = 0.0_f32;
    // The glide goes by the clock: frames counted are as far apart on every
    // machine, longer than the slowest takes to draw one, or a slow one would
    // count them further along.
    const APART: Duration = Duration::from_millis(30);
    // The next step comes before the last one's glide of 150ms is over: a
    // frame in which nothing moves draws nothing, which Criterion rejects.
    const STEP: usize = 4;
    let counts = counted_pass().is_some();
    let mut drawn = Instant::now();
    // Spaced out, they last long enough for the overview's skeletons to pulse.
    frames_settled(&mut window, draw_frame, |window| {
        if counts {
            std::thread::sleep(APART.saturating_sub(drawn.elapsed()));
            drawn = Instant::now();
        }
        lowest = lowest.min(f32::from(handle.offset().y));
        if frame.is_multiple_of(STEP) {
            // Ten steps down, ten back up.
            let lines = if (frame / (10 * STEP)).is_multiple_of(2) {
                -3.0
            } else {
                3.0
            };
            send(window, scroll_by(ScrollDelta::Lines(point(0.0, lines))));
        }
        frame += 1;
    });
    // The first passes are a frame or two, before the glide gets anywhere.
    assert!(
        frame < 32 || lowest < -SWIPE,
        "the wheel scrolled ({lowest}px in {frame} frames)"
    );
}

/// The pointer going from one of the sidebar's links to another and back,
/// beside the overview: each tints under it.
#[gpui::bench]
fn overview_hover(cx: &mut BenchAppContext<'_, '_>) {
    let (mut window, _) = gallery("components", cx);
    let mut down = false;
    frames(&mut window, |window| {
        down = !down;
        let y = if down { 0.7 } else { 0.4 };
        send(
            window,
            MouseMoveEvent {
                position: point(px(100.0), px(HEIGHT * y)),
                pressed_button: None,
                modifiers: Modifiers::default(),
            },
        );
    });
}

/// The whole overview in another theme.
#[gpui::bench]
fn overview_theme(cx: &mut BenchAppContext<'_, '_>) {
    let (mut window, _) = gallery("components", cx);
    let mut dark = false;
    frames(&mut window, |window| {
        dark = !dark;
        let mode = if dark { Mode::Dark } else { Mode::Light };
        window.update(|_, cx| Theme::set_mode(mode, cx));
    });
}

/// A drag of the Themes page's hue slider: a new theme at each step.
#[gpui::bench]
fn theme_drag(cx: &mut BenchAppContext<'_, '_>) {
    let (mut window, _) = gallery("themes", cx);
    // The slider is 288px wide at 16px from the left.
    let at = |step: usize| point(px(40.0 + (step * 7 % 240) as f32), px(360.0));
    send(
        &mut window,
        MouseDownEvent {
            position: at(0),
            click_count: 1,
            ..Default::default()
        },
    );
    let mut step = 0;
    let mut accents = HashSet::new();
    frames(&mut window, |window| {
        step += 1;
        send(
            window,
            MouseMoveEvent {
                position: at(step),
                pressed_button: Some(MouseButton::Left),
                modifiers: Modifiers::default(),
            },
        );
        accents.insert(window.update(|_, cx| cx.tokens().color.accent));
    });
    assert!(
        step < 32 || accents.len() > 10,
        "the drag changed the theme ({} accents in {step} steps)",
        accents.len()
    );
}

const PEOPLE: [&str; 4] = [
    "Ada Lovelace",
    "Grace Hopper",
    "Alan Turing",
    "Edsger Dijkstra",
];
const TEAMS: [&str; 3] = ["Design", "Engineering", "Research"];

fn person(row: usize) -> ListItem {
    ListItem::new(("row", row), PEOPLE[row % PEOPLE.len()])
        .description(format!("{}, #{row}", TEAMS[row % TEAMS.len()]))
        .on_click(|_, _, _| {})
}

fn people_table() -> Table {
    Table::new("people").columns([
        TableColumn::new("name", "Name"),
        TableColumn::new("team", "Team"),
        TableColumn::new("email", "Email"),
        TableColumn::new("score", "Score"),
    ])
}

fn person_cells(row: usize) -> TableRow {
    TableRow::new(format!("row-{row}")).cells([
        PEOPLE[row % PEOPLE.len()].to_owned(),
        TEAMS[row % TEAMS.len()].to_owned(),
        format!("person{row}@acme.dev"),
        (row * 37 % 1000).to_string(),
    ])
}

/// A long list or table that fills the window.
struct Rows {
    count: usize,
    table: bool,
    scroll: ScrollHandle,
}

impl Render for Rows {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        let rows = 0..self.count;
        div()
            .id("rows")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .contain_scroll(&self.scroll)
            .child(if self.table {
                people_table()
                    .rows(rows.map(person_cells))
                    .into_any_element()
            } else {
                List::new("people")
                    .dividers(true)
                    .items(rows.map(person))
                    .into_any_element()
            })
    }
}

fn rows_swipe(count: usize, table: bool, cx: &mut BenchAppContext<'_, '_>) {
    let scroll = ScrollHandle::new();
    let (mut window, _) = open(cx, |_| Rows {
        count,
        table,
        scroll: scroll.clone(),
    });
    swipe(&mut window, &scroll);
}

/// A list of 500 rows, all of them in the element tree.
#[gpui::bench]
fn list_500_swipe(cx: &mut BenchAppContext<'_, '_>) {
    rows_swipe(500, false, cx);
}

/// The same list or table with 10,000 rows, which builds only those in view.
struct VirtualRows {
    table: bool,
    scroll: ScrollHandle,
}

impl Render for VirtualRows {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .id("rows")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .contain_scroll(&self.scroll)
            .child(if self.table {
                people_table()
                    .virtual_rows(10_000, |row, _, _| person_cells(row))
                    .into_any_element()
            } else {
                List::new("people")
                    .dividers(true)
                    .virtual_items(10_000, |row, _, _| person(row))
                    .into_any_element()
            })
    }
}

fn virtual_rows_swipe(table: bool, cx: &mut BenchAppContext<'_, '_>) {
    let scroll = ScrollHandle::new();
    let (mut window, _) = open(cx, |_| VirtualRows {
        table,
        scroll: scroll.clone(),
    });
    swipe(&mut window, &scroll);
}

#[gpui::bench]
fn list_10000_virtual_swipe(cx: &mut BenchAppContext<'_, '_>) {
    virtual_rows_swipe(false, cx);
}

/// A table of 500 rows of four cells.
#[gpui::bench]
fn table_500_swipe(cx: &mut BenchAppContext<'_, '_>) {
    rows_swipe(500, true, cx);
}

#[gpui::bench]
fn table_10000_virtual_swipe(cx: &mut BenchAppContext<'_, '_>) {
    virtual_rows_swipe(true, cx);
}

/// A source file of 5,000 lines, in a page that scrolls.
struct Source {
    code: SharedString,
    scroll: ScrollHandle,
}

impl Render for Source {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .id("source")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .contain_scroll(&self.scroll)
            .child(
                CodeBlock::new("code", self.code.clone())
                    .language("rust")
                    .line_numbers(true),
            )
    }
}

#[gpui::bench]
fn code_5000_swipe(cx: &mut BenchAppContext<'_, '_>) {
    let piece = |n: usize| {
        format!(
            "/// Scales `value` by {n}.\nfn scale_{n}(value: u32) -> u32 {{\n    \
             let text = \"{n} times\"; // as asked\n    value * {n}\n}} // scale_{n}\n"
        )
    };
    let scroll = ScrollHandle::new();
    let (mut window, _) = open(cx, |_| Source {
        code: (1..=1000).map(piece).collect::<String>().into(),
        scroll: scroll.clone(),
    });
    swipe(&mut window, &scroll);
}

/// A page still loading: rows, below the spinner that says more are coming.
struct Loading;

impl Render for Loading {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size_full()
            .overflow_hidden()
            .child(Spinner::new("loading"))
            .child(List::new("people").items((0..40_usize).map(|row| {
                ListItem::new(("row", row), PEOPLE[row % PEOPLE.len()])
                    .description(TEAMS[row % TEAMS.len()])
            })))
    }
}

/// A page left alone while its spinner turns.
#[gpui::bench]
fn spinner_idle(cx: &mut BenchAppContext<'_, '_>) {
    let (mut window, _) = open(cx, |_| Loading);
    frames(&mut window, |_| {});
}

/// A sign-up form, whose first field is typed in.
#[derive(Default)]
struct Form {
    name: SharedString,
    edits: usize,
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div().size_full().p(px(20.0)).child(
            FormLayout::new("sign-up")
                .child(
                    TextInput::new("name", "Name")
                        .value(self.name.clone())
                        .on_change(cx.listener(|this, name: &SharedString, _, cx| {
                            this.name = name.clone();
                            this.edits += 1;
                            cx.notify();
                        })),
                )
                .child(TextInput::new("email", "Email").value("ada@acme.dev"))
                .child(TextInput::new("team", "Team").value("Engineering"))
                .child(TextArea::new("bio", "Bio").value("Mathematician and writer."))
                .child(Checkbox::new("terms", "Accept the terms"))
                .child(Button::new("save", "Save").variant(ButtonVariant::Primary)),
        )
    }
}

/// A character typed into, or deleted from, a form's field.
#[gpui::bench]
fn form_typing(cx: &mut BenchAppContext<'_, '_>) {
    let (mut window, form) = open(cx, |_| Form::default());
    let field = point(px(100.0), px(62.0));
    send(
        &mut window,
        MouseDownEvent {
            position: field,
            click_count: 1,
            ..Default::default()
        },
    );
    send(
        &mut window,
        MouseUpEvent {
            position: field,
            click_count: 1,
            ..Default::default()
        },
    );
    cx.run_until_idle();

    let mut keys = 0_usize;
    frames(&mut window, |window| {
        // By turns, so that a frame's work does not depend on how many ran.
        let deleting = keys % 2 == 1;
        keys += 1;
        let mut key =
            Keystroke::parse(if deleting { "backspace" } else { "a" }).expect("a keystroke");
        if !deleting {
            key.key_char = Some("a".into());
        }
        window.update(|window, cx| window.dispatch_keystroke(key, cx));
    });
    let edits = cx.read(|cx| form.read(cx).edits);
    assert!(edits > keys / 2, "{edits} edits for {keys} keys");
}

/// A long document in a text area.
struct Document {
    text: SharedString,
    edits: usize,
}

impl Render for Document {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div().size_full().p(px(20.0)).child(
            TextArea::new("document", "Document")
                .rows(20)
                .value(self.text.clone())
                .on_change(cx.listener(|this, text: &SharedString, _, cx| {
                    this.text = text.clone();
                    this.edits += 1;
                    cx.notify();
                })),
        )
    }
}

/// A character typed into, or deleted from, 200 KB of text.
#[gpui::bench]
fn text_area_typing(cx: &mut BenchAppContext<'_, '_>) {
    let line = "The quick brown fox jumps over the lazy dog.\n";
    let (mut window, document) = open(cx, |_| Document {
        text: line.repeat(200 * 1024 / line.len()).into(),
        edits: 0,
    });
    let position = point(px(100.0), px(100.0));
    send(
        &mut window,
        MouseDownEvent {
            position,
            click_count: 1,
            ..Default::default()
        },
    );
    send(
        &mut window,
        MouseUpEvent {
            position,
            click_count: 1,
            ..Default::default()
        },
    );
    cx.run_until_idle();

    let mut keys = 0_usize;
    frames(&mut window, |window| {
        let deleting = keys % 2 == 1;
        keys += 1;
        let mut key =
            Keystroke::parse(if deleting { "backspace" } else { "a" }).expect("a keystroke");
        if !deleting {
            key.key_char = Some("a".into());
        }
        window.update(|window, cx| window.dispatch_keystroke(key, cx));
    });
    let edits = cx.read(|cx| document.read(cx).edits);
    assert!(edits > keys / 2, "{edits} edits for {keys} keys");
}

/// A long answer still being written.
struct Answer {
    source: String,
}

impl Render for Answer {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .id("answer")
            .size_full()
            .overflow_y_scroll()
            .child(Markdown::new("text", self.source.clone()).streaming(true))
    }
}

/// A word added to, or taken from, the end of 10 KB of Markdown.
#[gpui::bench]
fn markdown_stream(cx: &mut BenchAppContext<'_, '_>) {
    const SECTION: &str = "## A section\n\nSome **bold** text, a [link](https://example.com) and \
        `code`, in a paragraph that is long enough to wrap in the window it is drawn in.\n\n\
        - One item\n- Another one, with _emphasis_\n\n\
        ```rust\nlet port = 8080;\n```\n\n\
        | Name | Role |\n| --- | --- |\n| Ada | Writer |\n\n";
    let source = SECTION.repeat(10_000 / SECTION.len()) + "The end";
    let (mut window, answer) = open(cx, |cx| {
        // All of the text at once, so that every frame draws as much.
        set_reduce_motion_preference(ReduceMotionPreference::Reduce, cx);
        Answer { source }
    });
    let mut words = 0_usize;
    frames(&mut window, |window| {
        words += 1;
        let grows = words % 2 == 1;
        window.update(|_, cx| {
            answer.update(cx, |answer, cx| {
                if grows {
                    answer.source.push_str(" word");
                } else {
                    let length = answer.source.len() - " word".len();
                    answer.source.truncate(length);
                }
                cx.notify();
            });
        });
    });
}

/// A conversation of questions and answers, the last still being written.
struct Chat {
    messages: usize,
    is_virtual: bool,
    source: String,
}

impl Chat {
    const ANSWER: &str = "The refresh token is **rotated** on every use, so the old one stops \
        working as soon as `refresh()` returns. Two requests at once race for it.\n\n\
        - Keep one refresh in flight\n- Let the others wait for it\n\n\
        ```rust\nlet token = session.refresh().await?;\n```\n\nThat closes the gap.";
}

fn message(index: usize, last: Option<&str>) -> ChatMessage {
    if index.is_multiple_of(2) {
        return ChatMessage::new(index, ChatMessageSender::User)
            .child(ChatMessageBubble::new().child("Why does the session expire?"));
    }
    let answer = last.unwrap_or(Chat::ANSWER).to_owned();
    ChatMessage::new(index, ChatMessageSender::Assistant)
        .child(Markdown::new("text", answer).streaming(last.is_some()))
}

impl Render for Chat {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        let (count, source) = (self.messages, self.source.clone());
        let build = move |index| message(index, (index + 1 == count).then_some(source.as_str()));
        let list = ChatMessageList::new("messages").streaming(true);
        ChatLayout::new("chat", ChatComposer::new("composer")).child(if self.is_virtual {
            list.virtual_messages(0..count, move |index, _, _| build(index))
        } else {
            list.children((0..count).map(build))
        })
    }
}

/// A word added to, or taken from, the last answer of a long conversation.
fn chat_streams(messages: usize, is_virtual: bool, cx: &mut BenchAppContext<'_, '_>) {
    let (mut window, chat) = open(cx, |cx| {
        set_reduce_motion_preference(ReduceMotionPreference::Reduce, cx);
        Chat {
            messages,
            is_virtual,
            source: Chat::ANSWER.to_owned(),
        }
    });
    let mut words = 0_usize;
    frames(&mut window, |window| {
        words += 1;
        let grows = words % 2 == 1;
        window.update(|_, cx| {
            chat.update(cx, |chat, cx| {
                if grows {
                    chat.source.push_str(" word");
                } else {
                    let length = chat.source.len() - " word".len();
                    chat.source.truncate(length);
                }
                cx.notify();
            });
        });
    });
}

/// 80 messages, all of them in the element tree.
#[gpui::bench]
fn chat_80_stream(cx: &mut BenchAppContext<'_, '_>) {
    chat_streams(80, false, cx);
}

/// 1,000 messages, of which the list builds only those in view.
#[gpui::bench]
fn chat_1000_virtual_stream(cx: &mut BenchAppContext<'_, '_>) {
    chat_streams(1000, true, cx);
}

gpui::bench_group!(
    benches,
    overview_swipe,
    overview_wheel,
    overview_hover,
    overview_theme,
    theme_drag,
    table_page_swipe,
    list_500_swipe,
    list_10000_virtual_swipe,
    table_500_swipe,
    table_10000_virtual_swipe,
    code_5000_swipe,
    spinner_idle,
    form_typing,
    text_area_typing,
    markdown_stream,
    chat_80_stream,
    chat_1000_virtual_stream,
);
gpui::bench_main!(benches);
