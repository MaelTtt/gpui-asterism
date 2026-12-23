# asterism-tokens

[Astryx](https://github.com/meta/astryx) design tokens as typed, `const` Rust
values: every bundled theme, light and dark. `no_std`, no dependencies, no
GPUI. Unofficial; not affiliated with or endorsed by Meta.

```rust
use asterism_tokens::{Mode, themes};

let t = themes::NEUTRAL.tokens(Mode::Dark);
assert_eq!(t.space.s4, 16.0);
let accent = t.color.accent; // 8-bit sRGB, straight alpha
```

Values are resolved at build time by Astryx core's own resolver from the
published `@astryxdesign/*` packages, so they match the web: lengths are CSS
pixels at a 16px root. For GPUI components built on these tokens, see
[gpui-asterism](https://github.com/maelttt/gpui-asterism).

The `custom` feature adds `custom::ThemeBuilder`, which makes a theme at
runtime from an accent, radius, type and motion scales, or single tokens, with
Astryx core's own math. The `file` feature adds `custom::ThemeFile`, the same
as JSON (with `serde`). Both use `std`.

Licensed under MIT or Apache-2.0. Token values are derived from Astryx, MIT,
© Meta Platforms, Inc.; icons and date formats also come from Lucide (ISC),
other MIT icon sets and Unicode CLDR (Unicode-3.0). See NOTICE.
