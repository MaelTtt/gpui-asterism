# AGENTS.md

Guidance for coding agents and contributors working in this repository.

## What this is

An unofficial port of Astryx (Meta's MIT-licensed design system) to GPUI.
Never claim affiliation with Meta. Keep the "Unofficial" wording in crate
descriptions, docs and README.

The library is Astryx for GPUI and nothing more: components, themes, fonts and
translations. `TitleBar`, `MenuBar` and `shortcut` are its only extras, the
visual parts a native window needs. What an app does around them (settings,
updates, installers, remembering where a window was) belongs to the app or a
starter in a repository of its own; `examples/desktop` may show it.

## Commands

```sh
cargo run                                  # gallery (default member)
cargo run -- --theme <name> --mode <light|dark>
cargo run -- --theme-file <file.json>      # draw with a JSON theme, again at each save
cargo xtask check [--full]                 # before a commit: formats, lints, tests; --full adds the docs and parity, as CI does
cargo xtask refresh                        # after porting or mapping: every generated file, coverage, README count
cargo test --workspace                     # unit, headless UI (tests/ui), doc
cargo xtask tokens [--check]               # tokens.json -> generated.rs
cargo xtask export-tokens [--check]        # Astryx packages -> tokens.json -> generated.rs
cargo xtask theme <file.ts> --out <file.rs> [--check] # an app's own defineTheme file -> Rust
cargo xtask parity <Component|all>         # compare against Astryx web (parity/README.md)
cargo xtask parity <Component> --case a,b  # only these cases; --fresh recaptures the web side
cargo xtask parity <Component|all> --rtl   # every case laid out right to left (most of the components pass)
cargo xtask parity <Component|all> --width 140  # every case in a narrow box, to find what does not shrink or wrap
cargo xtask parity <Component|all> --long  # every text with words added, for the same
cargo xtask shot [--theme a,b --mode dark] # headless gallery screenshots in target/shots
cargo xtask shot --page templates/login    # a gallery page: components[/<Title>], templates[/<slug>], themes
cargo xtask bench [name...]                # time frames (scrolling, typing...); --check compares allocations as CI does
cargo run --release --features profiler -- --smoothness  # how evenly the real window's frames come
cargo xtask astryx <Component>             # Astryx's props, theme targets and the rules read, parity coverage
cargo deny check
```

## Rules

- Values come from tokens. Components read `cx.tokens()`; never hard-code a
  color, spacing, radius or type value that Astryx defines as a token. Sizes
  Astryx hard-codes in its component source (switch track, thumb) may be
  constants, with a comment naming the Astryx source.
- Match the Astryx component: read its source under `packages/core/src/<Name>`
  (including any `plugins/` or sub-component files it composes) in the Astryx
  repository for variants, sizes, interactive states and token usage before
  adding or changing a component.
- When the web source leans on the browser (baseline alignment, font metric
  rounding, CSS counters, `opacity` on a group, pseudo-element struts), also
  read Astryx's native Swift port under
  `packages/native/apple/Sources/Astryx/<Name>` in the same repository. It
  shows how Astryx resolves that behavior outside a browser, which is
  usually what GPUI needs (its `List` markers, for example, are placed from
  the platform's own font metrics). It is not installed with the web
  packages; fetch it with
  `git clone --depth 1 --filter=blob:none --sparse https://github.com/meta/astryx`
  then `git sparse-checkout set packages/native`. Parity still compares
  against Astryx web: use the Swift port to tell a platform difference from
  a porting mistake, and to justify a comparator rule, not as the target.
- Never edit `crates/asterism-tokens/src/generated.rs` or `data/tokens.json` by
  hand. Change the exporter or xtask and regenerate. The `custom_theme`
  example's `acme_theme.rs` is generated too: run `cargo xtask refresh` after
  a change to the exporter, the tokens or the ported components.
- `tools/token-export/vendor/css-values.mjs` is a verbatim copy of Astryx's
  `packages/native/scripts/css-values.mjs`; update it only by copying a newer
  upstream file.
- Text a component shows or announces on its own (a button label, a
  marker, a counter) goes through `i18n::translate` with Astryx's message
  key, never as hard-coded English; the generator exports the English of
  each ported component's keys.
- Behavior (focus, keyboard, accessibility) comes from `gpui-base`
  primitives; do not reimplement it. Styling lives in this repository.
- Pin `gpui-kit` exactly; a GPUI Kit release can move to a newer GPUI.
- Components are `RenderOnce` builders: `new(...)` plus chained setters
  marked `#[must_use]`, one fluent chain in `render` (`when`, `when_some`,
  `map`). Interactive controls are controlled: `on_change` reports the next
  value by reference so `cx.listener` fits.
- Add a builder test for each component, and a headless test for behavior
  (clicks, keys, theme changes) in the file of its area under
  `crates/gpui-asterism/tests/ui/`. Helpers several areas use are in
  `common.rs`.
- For a visual change, run the gallery and look at it in light and dark and in
  more than one theme (`cargo xtask shot` renders every theme and mode to
  `target/shots` without a display).

## Committing

While working, run only what covers the change: `cargo clippy --workspace
--all-targets` finds every caller to update in seconds, then `cargo test -p
gpui-asterism --test ui <name>` and `cargo xtask parity <Component>`. Run
`cargo xtask check` once, when the change is finished; after a failure, run
again the step that failed. CI runs the docs and the whole parity comparison
on each push, so `--full` is for changes most components depend on.

Commit and push each feature once it is finished and tested: `cargo xtask
check` and, for a component, its parity run pass (`check --full` runs them
all). For focus, typing or pointer behavior, also try the real window with
`tools/real-window.py`. Keep one feature per commit, titled like the existing ones
("Port Stepper").

## Matching Astryx: the parity loop

`cargo xtask parity <Component>` is the check that a component matches
Astryx. It renders `parity/cases/<component>.json` with Astryx web in headless
Chrome and with gpui-asterism headless, then compares painted boxes, shadows,
glyphs and colors across all themes and modes (details in
`parity/README.md`). To port or fix a component:

1. Run `cargo xtask astryx <Component>` for Astryx's documented props (type,
   default) and theme targets, and which props existing cases exercise.
   Add or extend `parity/cases/<component>.json` with Astryx props covering
   every variant, size, plugin or sub-control feature the Rust API exposes,
   and state (`hover`, `pressed`, `focus`). When an interactive sub-control
   does not sit at the case's center (a row-expansion chevron, a clear button,
   a sort header), target it with `"pointer": [x, y]` so parity checks its
   hover/pressed paint instead of resting on empty space. Do not ship a
   ported feature or sub-control without a parity case exercising it.
2. Map any new props in `crates/parity/src/cases/`: each component has a
   props struct with Astryx's web names, which rejects unknown props, and an
   entry in `cases.rs`'s `MAPPINGS`. Option enums implement `AstryxValue`
   (`astryx_values!`) with Astryx's names, so an `Astryx<T>` field reads
   them; add each one to the contract test there, which fails when Astryx
   documents a value the enum lacks. `docs/coverage.md` comes from
   these structs; `cargo xtask refresh` rewrites it. Give the component a
   row in `docs/components.md`, its name in the README, and an example in
   the gallery (`crates/gallery/src/demos/`, listed in `demos.rs`).
   `cargo test` fails on a mapped prop no case sets
   (`crates/parity/src/coverage.rs`).
3. Run `cargo xtask parity <Component>` (narrow with `--theme`/`--mode`/`--case` while
   iterating).
4. Fix the component until it exits 0. Read `target/parity/<component>/report.md`
   and the side-by-side PNGs for the details. Never widen a tolerance to get
   a pass. If a finding is a gap a component cannot close (a missing token
   export, a GPUI limitation), say so in `docs/known-gaps.md` instead, and
   once its cause is measured list the capture in
   `parity/expected-failures.json` (parity/README.md "Expected failures").
   Before calling a finding a platform difference, check how Astryx's Swift
   port handles it (see Rules above).
5. Read every theme rule the component's targets export: `cargo test` fails
   on an unread one (`crates/parity/src/audit.rs`, parity/README.md "Theme
   rules read").
