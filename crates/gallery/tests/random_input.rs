//! Random clicks, keys, drags, scrolls and resizes on the gallery's pages:
//! whatever comes, nothing panics.
//!
//! `RANDOM_PAGE=components/Table RANDOM_SEED=7 RANDOM_STEPS=2000 cargo test
//! -p gallery --test random_input` plays one page's steps again, or more.

#![expect(clippy::print_stdout, reason = "a failure shows the steps to it")]

// GPUI's test macro expands to `gpui::` paths.
extern crate gpui_kit as gpui;

use std::{env, time::Duration};

use gallery::{Gallery, Page, Template};
use gpui_asterism::{
    AppContext as _, Entity, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton, Pixels,
    Point, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px, size,
    test::TestQueryExt as _,
};
use gpui_kit::base::Root;

const KEYS: &[&str] = &[
    "tab",
    "tab",
    "shift-tab",
    "enter",
    "enter",
    "space",
    "escape",
    "up",
    "down",
    "down",
    "left",
    "right",
    "home",
    "end",
    "pageup",
    "pagedown",
    "backspace",
    "delete",
    "shift-f10",
    "secondary-a",
    "secondary-c",
    "secondary-x",
    "secondary-v",
    "secondary-z",
    "secondary-k",
    "shift-right",
    "shift-up",
];

const TEXTS: &[&str] = &[
    "a",
    "12",
    "-",
    "/",
    "@",
    "é",
    "שלום",
    "日本",
    "👩‍👩‍👧",
    " ",
    "x y",
];

/// Where the page starts, right of the sidebar and below the top bar, whose
/// links lead to other pages.
const PAGE_LEFT: f32 = 230.0;
const PAGE_TOP: f32 = 110.0;

/// Xorshift: the same steps for a seed on every machine.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, end: usize) -> usize {
        (self.next() % end.max(1) as u64) as usize
    }

    fn of<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }

    fn between(&mut self, start: f32, end: f32) -> f32 {
        start + (end - start) * (self.below(10_000) as f32 / 10_000.0)
    }
}

fn mount(cx: &mut TestAppContext) -> (Entity<Gallery>, &mut VisualTestContext) {
    cx.update(gpui_asterism::init);
    let mut gallery = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Gallery::new());
        gallery = Some(view.clone());
        Root::new(view, window, cx)
    });
    cx.update(|window, _| window.activate_window());
    cx.simulate_resize(size(px(1280.0), px(860.0)));
    (gallery.unwrap(), cx)
}

fn frame(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
    });
}

/// Somewhere on the page, most often on an element.
fn place(random: &mut Random, cx: &mut VisualTestContext) -> Point<Pixels> {
    let view = cx.update(|window, _| window.viewport_size());
    let (right, bottom) = (f32::from(view.width), f32::from(view.height));
    if random.below(5) > 0 {
        let centers: Vec<_> = cx.update(|window, _| {
            window
                .elements()
                .iter()
                .map(|element| element.bounds())
                .filter(|bounds| bounds.size.width < px(900.0))
                .map(|bounds| bounds.center())
                .filter(|at| at.x > px(PAGE_LEFT) && at.x < px(right))
                .filter(|at| at.y > px(PAGE_TOP) && at.y < px(bottom))
                .collect()
        });
        if !centers.is_empty() {
            return random.of(&centers);
        }
    }
    point(
        px(random.between(PAGE_LEFT, right.max(PAGE_LEFT + 1.0))),
        px(random.between(PAGE_TOP, bottom.max(PAGE_TOP + 1.0))),
    )
}

fn step(random: &mut Random, cx: &mut VisualTestContext) {
    let none = Modifiers::default();
    match random.below(20) {
        0..=6 => {
            let at = place(random, cx);
            println!("click {at:?}");
            cx.simulate_mouse_move(at, None, none);
            cx.simulate_click(at, none);
        }
        7 => {
            let at = place(random, cx);
            println!("right-click {at:?}");
            cx.simulate_mouse_move(at, None, none);
            cx.simulate_mouse_down(at, MouseButton::Right, none);
            cx.simulate_mouse_up(at, MouseButton::Right, none);
        }
        8 => {
            let at = place(random, cx);
            println!("hover {at:?}");
            cx.simulate_mouse_move(at, None, none);
        }
        9 | 10 => {
            let (from, to) = (place(random, cx), place(random, cx));
            println!("drag {from:?} to {to:?}");
            cx.simulate_mouse_move(from, None, none);
            cx.simulate_mouse_down(from, MouseButton::Left, none);
            for part in 1..=4 {
                let at = from + (to - from) * (part as f32 / 4.0);
                cx.simulate_mouse_move(at, Some(MouseButton::Left), none);
                frame(cx, 16);
            }
            cx.simulate_mouse_up(to, MouseButton::Left, none);
        }
        11 => {
            let (at, dy) = (place(random, cx), random.between(-600.0, 600.0));
            println!("scroll {at:?} {dy}");
            cx.simulate_event(ScrollEvent {
                position: at,
                delta: ScrollDelta::Pixels(point(px(dy / 4.0), px(dy))),
                ..Default::default()
            });
        }
        12 if random.below(4) == 0 => {
            let (width, height) = (random.between(200.0, 1600.0), random.between(150.0, 1000.0));
            println!("resize {width} {height}");
            cx.simulate_resize(size(px(width), px(height)));
        }
        12 | 13 => {
            let text = random.of(TEXTS);
            println!("type {text}");
            cx.simulate_input(text);
        }
        _ => {
            let key = random.of(KEYS);
            println!("press {key}");
            let os = cx.update(|_, cx| cx.platform_info().os);
            let keystroke = Keystroke::parse_with_os(key, os).unwrap();
            cx.simulate_event(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            cx.simulate_event(KeyUpEvent { keystroke });
        }
    }
    frame(cx, random.of(&[0, 16, 16, 100, 600, 6000]));
}

fn play(
    gallery: &Entity<Gallery>,
    page: &Page,
    steps: usize,
    random: &mut Random,
    cx: &mut VisualTestContext,
) {
    for at in 0..steps {
        // Back to the page as it opens, now and then.
        if at % 150 == 0 || gallery.read_with(cx, |gallery, _| gallery.page() != page) {
            println!("open {page:?}");
            cx.simulate_resize(size(px(1280.0), px(860.0)));
            gallery.update(cx, |gallery, cx| {
                *gallery = Gallery::new().with_page(page.clone());
                cx.notify();
            });
            for _ in 0..3 {
                frame(cx, 100);
            }
        }
        step(random, cx);
    }
}

/// Plays the templates, or the page asked for. An odd seed has a screen
/// reader listen.
fn play_pages(seed: u64, steps: usize, cx: &mut TestAppContext) {
    let pages = match env::var("RANDOM_PAGE") {
        Ok(name) => vec![Page::parse(&name).expect("a page's name")],
        Err(_) => Template::ALL.map(|it| Page::Templates(Some(it))).to_vec(),
    };
    let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let (gallery, cx) = mount(cx);
    if seed % 2 == 1 {
        cx.simulate_accessibility_activation();
    }
    for page in &pages {
        play(&gallery, page, steps, &mut random, cx);
    }
}

fn number(name: &str, default: u64) -> u64 {
    env::var(name).map_or(default, |value| value.parse().unwrap())
}

#[gpui::test]
fn random_input_breaks_no_page(cx: &mut TestAppContext) {
    let steps = number("RANDOM_STEPS", 30) as usize;
    play_pages(number("RANDOM_SEED", 1), steps, cx);
}
