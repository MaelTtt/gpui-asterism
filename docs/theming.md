# Theming

```rust
use gpui_asterism::{Theme, tokens::{Mode, themes}};

Theme::set_theme(&themes::NEUTRAL, cx); // keeps the mode
Theme::set_mode(Mode::Dark, cx);        // stops following the system
Theme::follow_system(cx);               // follow light/dark again
let t = cx.tokens();                    // typed tokens: t.color.accent, t.space.s4, ...
```

The default follows the system appearance; `gpui_asterism::open_window` keeps
it in sync. Changes also reach GPUI Kit's base theme, so scrollbars and other
foundation pieces match.

Scrollbars show while a container scrolls. To choose otherwise, set the mode in
the base theme; a later theme change keeps it:

```rust
use gpui_asterism::base::{ScrollbarMode, Theme};

let base = Theme::global_mut(cx);
base.scrollbar = base.scrollbar.clone().with_mode(ScrollbarMode::Always);
```

`cx.tokens()` is a shared handle (`Rc<Tokens>`): keep it as long as you need,
and pass `&t` where a function takes `&Tokens`.

## Your own theme, in the gallery

`cargo run -- --page themes` opens a page to make one: start from a bundled
theme and change its accent, neutral colors, contrast, corners, text sizes,
fonts and any single token. The whole gallery draws with it at each step, and
the page gives it as JSON or as Rust to copy into an app. The next section
shows both.

To go on with a theme later, save its JSON and open it with
`cargo run -- --page themes --theme-file theme.json`. The page never writes to
the file, and a save made elsewhere replaces what the page shows.

## Your own theme, at runtime

`ThemeBuilder` makes a theme from another while the app runs, with nothing to
install or generate:

```rust
use gpui_asterism::{Theme, tokens::{Color, Token, TokenValue, custom::ThemeBuilder, themes}};

let theme = ThemeBuilder::new("acme", &themes::NEUTRAL)
    .accent(Color::rgba(0x7C3A_EDFF))   // and neutral colors of its hue
    .radius(4.0, 1.5)
    .type_scale(14.0, 1.2)
    .set(Token::ColorBackgroundBody, TokenValue::Color(Color::rgba(0xFAFA_F9FF)))
    .build();
Theme::set_theme(theme, cx);
```

The scales are ports of Astryx core's: `accent`, `neutral_style`, `contrast`,
`radius`, `type_scale` and `motion` give the values `defineTheme` gives, which
a test compares with core's own. Any token can also be `set` on its own, or
made to `follow` another. Tokens that depend on a changed one follow it (the
focus ring follows the accent), and so do the base theme's component styles.

Building a theme takes well under a millisecond, so a color picker can apply
one at each step of a drag. A theme is freed once another replaces it; only
lists of font families stay, each distinct one once.

The same can come from a JSON file, with the fields of `defineTheme`:

```json
{
  "name": "acme",
  "extends": "neutral",
  "color": {"accent": ["#7C3AED", "#A78BFA"], "neutralStyle": "warm", "contrast": "high"},
  "radius": {"base": 4, "multiplier": 1.5},
  "typography": {
    "scale": {"base": 14, "ratio": 1.2},
    "body": {"family": "Inter", "fallbacks": "sans-serif"}
  },
  "motion": {"fast": 100, "medium": 250, "ratio": 0.75},
  "tokens": {
    "--color-background-body": ["#FAFAF9", "#0C0A09"],
    "--color-text-accent": "var(--color-text-primary)"
  }
}
```

```rust,ignore
Theme::watch_file("theme.json", cx, |loaded, _| {
    if let Err(error) = loaded {
        eprintln!("theme.json: {error}");
    }
})
.detach();
```

`watch_file` draws with the file at once and again each time it is saved. A
file with a mistake leaves the theme in use and says what is wrong
(`color.accent: "red" is no hex color`). `Theme::load_file` reads it once, and
`ThemeFile` reads and writes the JSON itself. Only `name` is required, a
`[light, dark]` pair can stand for any color or token, and `extends` names a
bundled theme. Try one on the gallery with `cargo run -- --theme-file
theme.json`.

Two things differ from `defineTheme`: component styles of your own
(`components`) need the generator below, and with a `type_scale`, Butter,
Gothic and Y2K keep the typeface they give display text.

## Your own theme, from `defineTheme`

Or write it as an Astryx theme, with `defineTheme`, and generate Rust from it:

```ts
// acmeTheme.ts
import {defineTheme} from '@astryxdesign/core/theme';
import {neutralTheme} from '@astryxdesign/theme-neutral';

export const acmeTheme = defineTheme({
  name: 'acme',
  extends: neutralTheme,
  color: {accent: '#7C3AED'},
  radius: {base: 4, multiplier: 1.5},
  components: {button: {base: {borderRadius: 'var(--radius-full)'}}},
});
```

```sh
# In a checkout of this repository, at the version your app uses.
cargo xtask theme ../my-app/acmeTheme.ts --out ../my-app/src/acme_theme.rs
```

```rust,ignore
mod acme_theme;

Theme::set_theme(&acme_theme::ACME, cx);
```

Astryx core itself resolves the theme, so its color, type, radius and motion
scales, `themePalette()`, `[light, dark]` pairs and `var()` references give
the values they give on the web. The command needs Node 20 or later and pnpm;
the app needs neither. Astryx, its published themes and React come from this
repository's pinned versions, while other packages a theme imports, such as
an icon library, come from the `node_modules` beside it. Name the export when
a file has several themes (`acmeTheme.ts#acmeTheme`), and run it with
`--check` in CI to fail when the Rust is out of date. The file is generated
for one version of gpui-asterism and says so at compile time if another needs it
generated again.

`cargo run -p gpui-asterism --example custom_theme` shows
[an example](../crates/gpui-asterism/examples/custom_theme).

A theme can hold more than GPUI components here draw. The command warns about
each of these and leaves it out: CSS properties and selectors without a Rust
form, variants of the app's own (`variant:primary-muted`), indicators,
component icon slots, component rules in `onDark` and `onLight`, and tokens
Astryx does not have. An icon that is not made of paths, circles and
rectangles in `currentColor` falls back to core's, also with a warning.
`adaptations` (values for a touch screen or a narrow window) are left out too,
without a warning. A generated theme is compiled in; `ThemeBuilder` can start
from it to change it at runtime.

## Component styles and fonts

Themes also restyle single components (Astryx's `theme.components`): a
square Button in y2k, its own Badge and Card hues, a heading font. These rules
are exported with the tokens (`Tokens::component`) and each component applies
its own. The Rust crate carries the rules of ported components only;
`data/tokens.json` keeps every theme's full set. A rule that sets color
tokens, such as a Card's ink colors, applies to everything inside that
component. Each theme's status icons (core's solid icons, Lucide's outlines in
the published themes) are exported the same way, as path data in each tokens
theme's `icons`.

Every component matches Astryx web in all eight themes, light and dark, by
`cargo xtask parity`, which compares what each side paints and their
screenshots and runs in CI (see [parity/README.md](../parity/README.md)).

The fonts the eight themes name come with the crate
([asterism-fonts](../crates/asterism-fonts/README.md)), about 10 MB in the
binary, and those of the theme in use are loaded when it is set. A custom
theme can name them too. To leave them out, turn off the `fonts` feature,
which is on by default:

```toml
gpui-asterism = { version = "0.1", default-features = false, features = ["x11"] }
```

Font stacks resolve like a browser: the first family in the theme's CSS stack
that is bundled or installed wins (on Linux, an installed family can stand in
for the bundled one of the same name), and CSS generics (`system-ui`, `monospace`, `serif`) expand to
the platform's usual families. On Linux, `monospace` follows fontconfig, as
Chrome does. After adding fonts with
`cx.text_system().add_fonts`, call `Theme::refresh_fonts(cx)`.
