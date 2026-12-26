# Performance

`cargo xtask bench` times the frames of `crates/bench`: scrolling, hovering
and switching the theme of the gallery, scrolling a list and a table of 500
rows, typing in a form and streaming Markdown. Each frame sends one input the way the platform
does and draws what it asks for, in a release build and without a window, so
it measures the work in a frame, not when the frame reaches the screen.

```sh
cargo xtask bench                    # every scenario
cargo xtask bench overview_swipe     # only these scenarios
cargo xtask bench --check            # fail if frames do over 10% more work; --shard 1/2 checks half
cargo xtask bench --save             # record that work after a change meant to alter it
```

A frame has 16.7 ms on a 60 Hz display, 8.3 ms at 120 Hz and 4.2 ms at 240 Hz.
Medians on a Ryzen 7 7800X3D and a GeForce RTX 5070 (Linux, December 2026):

| Scenario | What a frame does | Median |
| --- | --- | --- |
| `overview_swipe`, `overview_wheel` | scrolls the overview, by touchpad or wheel | 2.1 ms |
| `overview_hover` | moves the pointer between the sidebar's links beside it | 2.9 ms |
| `overview_theme` | switches it between light and dark | 3.1 ms |
| `theme_drag` | drags the Themes page's hue slider, a new theme at each step | 2.3 ms |
| `table_page_swipe` | scrolls the Table page | 2.4 ms |
| `list_500_swipe` | scrolls a `List` of 500 items | 7.6 ms |
| `list_10000_virtual_swipe` | scrolls a `List` of 10,000 `virtual_items` | 0.6 ms |
| `table_500_swipe` | scrolls a `Table` of 500 rows of four cells | 10.4 ms |
| `table_10000_virtual_swipe` | scrolls a `Table` of 10,000 `virtual_rows` | 1.6 ms |
| `code_5000_swipe` | scrolls a page with a `CodeBlock` of 5,000 lines of Rust | 0.5 ms |
| `spinner_idle` | turns a `Spinner` above a `List` of 40 items | 0.05 ms |
| `form_typing` | types or deletes a character | 0.5 ms |
| `text_area_typing` | the same in 200 KB of text | 0.7 ms |
| `markdown_stream` | adds a word to 10 KB of streamed `Markdown`, or takes it away | 5.6 ms |
| `chat_80_stream` | the same in the last of 80 messages of a `ChatLayout` | 6.0 ms |
| `chat_1000_virtual_stream` | the same with 1,000 `virtual_messages` | 1.1 ms |

A frame rebuilds everything in its view, whatever changed, so most animations
cost as much as scrolling, and `List` and `Table` build every row, on screen
or not. Give a long `List` its rows through `virtual_items` instead, a long
`Table` through `virtual_rows` and a long `ChatMessageList` through
`virtual_messages`: they build only those in view, so their length hardly
matters. Some animations are cheaper: the window turns a `Spinner` in
the scene it already has, without rebuilding the view (except under reduced
motion, where GPUI would hold it still and Astryx only slows it down), a
`Skeleton` rebuilds its view only when its opacity steps, at most 60 times a
second however many there are, and a pulsing `StatusDot` or a message being
sent 30 times. These and an indeterminate `ProgressBar` rebuild nothing while
they are scrolled out of view. Put what seldom changes in a view of its own and
embed it with `Entity::cached`, as the gallery does its sidebar; but not while
`Window::is_a11y_active`, since GPUI leaves a cached view out of what it tells
a screen reader. `cargo run` is a debug build; its dependencies are optimized,
so its frames take only a little longer, but judge smoothness with
`cargo run --release`. An app needs the same `[profile.dev.package]` as this
workspace's `Cargo.toml` for smooth debug builds: Cargo reads profiles only
from the app's own.

To see how evenly frames come on a machine, let the gallery scroll by itself
in its real window, by touchpad and then by wheel, for about 20 seconds. Leave
the window in front until it closes:

```sh
cargo run --release --features profiler -- --smoothness    # or --page components/Table
```

It prints the time between frames and how many came late for the display. It
sends the scroll events itself, so it does not measure the touchpad or mouse.

Times depend on the machine, so CI runs `--check`, which counts each frame's
heap allocations against `crates/bench/allocations.json`. They follow how
much a frame builds, but not how long layout or painting take, which only the
timed run shows. The check counts the same few frames on every machine, spread
over the whole page for a scenario that scrolls, so two runs differ by less
than 1%.
