//! `--smoothness`: scrolls the page by itself in the real window, by touchpad
//! and then by mouse wheel, and prints how evenly its frames came.
//!
//! `cargo xtask bench` measures the work in a frame without a window; this
//! measures the frames of this machine, display and compositor. It times when
//! frames are handed to the compositor, not when the display shows them.

#![allow(clippy::print_stdout)]

use std::time::{Duration, Instant};

use gpui_asterism::{
    gpui::{InputEvent as _, ScrollDelta, ScrollEvent, profiler::FrameDurationSnapshot},
    *,
};

/// Left for the first frames, which load fonts and compile shaders.
const SETTLE: Duration = Duration::from_secs(2);
const PASS: Duration = Duration::from_secs(8);

/// How fast the touchpad pass scrolls, in pixels a second.
const SPEED: f32 = 2000.0;
/// How often the wheel pass turns the wheel by a step.
const STEP: Duration = Duration::from_millis(80);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Input {
    Touchpad,
    Wheel,
}

struct Run {
    scroll: ScrollHandle,
    input: Input,
    started: Instant,
    /// When the input last moved.
    moved: Instant,
    /// 1 toward the top, -1 toward the end.
    direction: f32,
    /// Whether another window had the focus: GPUI times no frames then.
    unfocused: bool,
    before: FrameDurationSnapshot,
}

/// Measures `scroll`'s container in `window`, then quits.
pub(crate) fn measure(scroll: ScrollHandle, window: &Window) {
    settle(scroll, Instant::now(), window);
}

fn settle(scroll: ScrollHandle, opened: Instant, window: &Window) {
    window.on_next_frame(move |window, cx| {
        window.refresh();
        if opened.elapsed() < SETTLE {
            return settle(scroll, opened, window);
        }
        if scroll.max_offset().y <= px(0.0) {
            eprintln!("this page does not scroll; choose a longer one with --page");
            return cx.quit();
        }
        describe(window);
        start(scroll, Input::Touchpad, window);
    });
}

fn describe(window: &Window) {
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let gpui = if cfg!(feature = "gpui-fast") {
        "gpui-fast"
    } else {
        "gpui"
    };
    let gpu = window
        .gpu_specs()
        .map_or_else(|| "unknown GPU".to_owned(), |gpu| gpu.device_name);
    let size = window.viewport_size();
    println!(
        "{build} build, {gpui}, {gpu}, {:.0}x{:.0} at scale {}",
        f32::from(size.width),
        f32::from(size.height),
        window.scale_factor()
    );
}

fn start(scroll: ScrollHandle, input: Input, window: &Window) {
    let now = Instant::now();
    step(
        Run {
            scroll,
            input,
            started: now,
            moved: now,
            direction: -1.0,
            unfocused: false,
            before: window.frame_duration_snapshot(),
        },
        window,
    );
}

fn step(mut run: Run, window: &Window) {
    window.on_next_frame(move |window, cx| {
        run.unfocused |= !window.is_window_active();
        if run.started.elapsed() >= PASS {
            if run.unfocused {
                eprintln!("the window lost the focus; run this again and leave it in front");
                return cx.quit();
            }
            report(&run, window);
            return match run.input {
                Input::Touchpad => start(run.scroll, Input::Wheel, window),
                Input::Wheel => cx.quit(),
            };
        }
        let (at, max) = (run.scroll.offset().y, run.scroll.max_offset().y);
        if at <= -max + px(0.5) {
            run.direction = 1.0;
        } else if at >= px(-0.5) {
            run.direction = -1.0;
        }
        let since = run.moved.elapsed();
        let delta = match run.input {
            Input::Touchpad => Some(ScrollDelta::Pixels(point(
                px(0.0),
                px(SPEED * since.as_secs_f32() * run.direction),
            ))),
            Input::Wheel => {
                (since >= STEP).then(|| ScrollDelta::Lines(point(0.0, 3.0 * run.direction)))
            }
        };
        if let Some(delta) = delta {
            run.moved = Instant::now();
            let size = window.viewport_size();
            let event = ScrollEvent {
                position: point(size.width * 0.6, size.height * 0.6),
                delta,
                ..Default::default()
            };
            window.dispatch_event(event.to_platform_input(), cx);
        }
        step(run, window);
    });
}

fn report(run: &Run, window: &Window) {
    let now = window.frame_duration_snapshot();
    let mut intervals = now.present_interval_histogram.clone();
    let mut draws = now.draw_duration_histogram.clone();
    if intervals
        .subtract(&run.before.present_interval_histogram)
        .is_err()
        || draws.subtract(&run.before.draw_duration_histogram).is_err()
    {
        eprintln!("the frame times could not be read");
        return;
    }
    let ms = |nanos: u64| nanos as f64 / 1e6;
    let name = match run.input {
        Input::Touchpad => "touchpad",
        Input::Wheel => "wheel",
    };
    println!(
        "\n{name}: {} frames in {} s",
        intervals.len(),
        PASS.as_secs()
    );
    for (label, times) in [("between frames", &intervals), ("drawing a frame", &draws)] {
        println!(
            "  {label:<16} median {:>6.2} ms   slowest 5% {:>6.2} ms   1% {:>6.2} ms   worst {:>6.2} ms",
            ms(times.value_at_quantile(0.5)),
            ms(times.value_at_quantile(0.95)),
            ms(times.value_at_quantile(0.99)),
            ms(times.max()),
        );
    }
    let refresh = now
        .by_refresh_interval
        .iter()
        .max_by_key(|frames| frames.frames_drawn)
        .and_then(|frames| frames.refresh_interval);
    let Some(refresh) = refresh else {
        println!("  the display's refresh rate is unknown");
        return;
    };
    // A frame that came half a refresh late missed the one it was for.
    let late = u64::try_from(refresh.as_nanos() * 3 / 2).unwrap_or(u64::MAX);
    let skipped = intervals.count_between(late, u64::MAX);
    println!(
        "  display at {:.0} Hz ({:.2} ms a frame): {skipped} frames came late ({:.1}%)",
        1.0 / refresh.as_secs_f64(),
        refresh.as_secs_f64() * 1e3,
        skipped as f64 / intervals.len().max(1) as f64 * 100.0
    );
}
