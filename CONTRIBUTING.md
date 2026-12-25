# Contributing

[AGENTS.md](AGENTS.md) lists the commands, the rules the code follows and how
to port a component, for people as well as coding agents. Before you open a
pull request, run:

```sh
cargo xtask check                 # formats, then clippy, tests, docs and the rest of CI
cargo xtask parity <Component>    # for each component you changed
```

The parity check needs Node and pnpm; [parity/README.md](parity/README.md)
explains it.

Material from another project (an icon, a palette, a data file) needs its
license in [NOTICE](NOTICE), also when Astryx brings it.

## Driving the gallery from a script

The `driver` feature (GPUI Kit's, also a feature of `gpui-asterism` for apps)
drives the real window in debug builds: clicks, keys, scrolling and element
queries by role or label.

```sh
printf 'wait 500\nfind role:button\nquit\n' |
  GPUI_KIT_DRIVER=stdin cargo run --features driver -- --page components/Dialog
```

On Linux the driver's screenshots, recordings and typing do not work.
`tools/real-window.py` makes up for the pictures and the typing: it takes the
same commands, runs the app in a compositor of its own that shows nothing on
the screen (labwc), photographs it with grim and types with wtype.

```sh
tools/real-window.py -- --page components/PowerSearch <<'EOF'
click label:"Search voyages"
type crew
screenshot target/shots/typed.png
EOF
```

`cargo xtask shot` renders pages without a window, on every system.

## Repository layout

| Path | What |
| --- | --- |
| `crates/asterism-tokens` | `no_std`, zero-dependency typed tokens for every theme and mode, usable without GPUI |
| `crates/gpui-asterism` | the theme global and components |
| `crates/gallery` | the showcase app (`cargo run`) |
| `crates/bench` | how long frames take (`cargo xtask bench`) |
| `tools` | the Node tools, one pnpm workspace with one lockfile; the pinned `@astryxdesign/*` versions are its catalog (`pnpm-workspace.yaml`) |
| `tools/token-export` | Node exporter: Astryx core's resolver |
| `crates/parity` | the parity check against Astryx web, and `gallery-shot` (headless gallery screenshots) |
| `parity` | parity cases and `contracts.json`, Astryx's documented props per component |
| `tools/parity-web` | the web side of the parity check: headless Chrome and the DOM walker |
| `xtask` | `cargo xtask tokens` (Rust codegen), `export-tokens` (Node + codegen), `theme` (an app's own theme), `parity`, `shot`, `bench`, `astryx`, `check` (what CI runs), `refresh` (every generated file) |

### Updating Astryx

1. Bump the `@astryxdesign/*` versions in the catalog in
   `tools/pnpm-workspace.yaml` and run `pnpm install` in `tools`.
2. Run `cargo xtask export-tokens`, review the diff of
   `crates/asterism-tokens/data/tokens.json` and `parity/contracts.json`, and
   commit them with the generated Rust.
3. Run `cargo test --workspace` (the contract test lists option values
   Astryx added) and `cargo xtask parity all`.

CI fails when the committed tokens, contracts or generated Rust drift from
the pinned packages.
