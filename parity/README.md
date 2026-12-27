# Parity with Astryx web

`cargo xtask parity <Component>` checks that a gpui-asterism component paints
what the Astryx React component paints, case by case, in every theme and mode.
It exits 0 only when every case matches, but for the few listed as [expected
failures](#expected-failures).

```sh
cargo xtask parity Button                          # all 8 themes, light and dark
cargo xtask parity Badge --theme neutral --mode dark
cargo xtask parity all                             # every file in parity/cases
cargo xtask parity RadioList --case horizontal,sm  # render and compare only these cases
cargo xtask parity Text --fresh                    # recapture the web side
cargo xtask parity Text --rtl                      # every case laid out right to left
cargo xtask parity Text --width 140                # every case in a box 140 pixels wide
```

`--width` gives every case that `"width"`, to find what does not wrap, shrink
or cut itself where Astryx's does, and reports in `target/parity-140`. It is
for exploring: some cases then fail for the harness rather than the component
(a `pointer` lands beside a control that moved, content the box cuts at its
edge is counted on one side only). Give a real difference a case of its own.

`--long` adds words to every text a case shows, for the same kind of search,
and reports in `target/parity-long`. The two go together.

`--rtl` sets `"rtl": true` on every case (below) and reports in
`target/parity-rtl`, apart from the usual captures. Most of
the components pass it, and CI does not run it. Such a case starts at its
right edge, so both sides measure it from there: a width GPUI rounds moves
nothing inside it. The case is a mirror image of the left-to-right one: an
overlay case's `at`, and every `pointer` and `clicks`, count from the right,
and `--rtl` swaps the left and right arrow keys in `keys`. A case wider than
the page (Typeahead's `cut-item`) runs off its left side, where Chrome's
screenshot is blank, so it fails.

A web capture is reused while nothing it depends on changed: the case file,
the `tools/parity-web` harness, the `tools` lockfile, the bundled fonts,
`$CHROME`, and the theme and mode (a hash of them is `web.key` next to each `web.json`). `--case`
narrows the GPUI side only: a stale web capture is recaptured whole. Each run
first copies the case file to `target/parity/<component>/cases.json`, which both
sides read, so editing a case file mid-run cannot split them.

The web captures come first: up to 8 Chrome instances, one per core, each take
the next few themes and modes of the component with the most cases left. Then
one GPUI process renders and compares every component on all cores, a theme and
mode of one component at a time per thread. On both sides, cases at rest share
screenshots of their page; a case with a state gets its own. The optimized dev
profile for the rasterizer and PNG crates (root `Cargo.toml`) keeps that fast
in debug builds.

CI keeps the web captures between runs, of failed runs too, so a run captures
only what its changes made stale. A change to the harness or the lockfile makes
all of them stale, and capturing them takes most of a run, so CI divides the
components over four runners: `parity all --shard 1/4` checks the first part.

Requirements: Node with pnpm. Each run first installs the locked packages
(`pnpm install --frozen-lockfile` in `tools`, quick when nothing changed), so
captures never come from packages the lockfile no longer names. The web side
runs a pinned Chrome for Testing build (`CHROME_BUILD` in
`tools/parity-web/chrome.mjs`), downloaded into `target/parity-chrome` on first
use. Setting `$CHROME` to another binary overrides it, for debugging only:
layout rounding and text rasterization change between Chrome releases.

GPUI renders on any Vulkan or OpenGL adapter, including a software one: CI
runs the whole check on lavapipe (`mesa-vulkan-drivers`) with no GPU.

## How it works

1. `parity/cases/<component>.json` lists cases: Astryx props, an optional
   `state` (`hover`, `pressed`, `focus`, `contextmenu`, `drag`), `keys` pressed after the state
   (by web name, a held key before it as in `Alt+ArrowDown`; `Escape` dismisses a hint that focus opens, `Tab` moves on
   to a control past the first; the web side hides the other cases while it
   shoots one with keys, as a message typing brings up can reach over the
   next), `clicks` (a list of `[x, y]` like `pointer`)
   made one after the other before a state, for what only shows part-way
   through (the preview of a Calendar's range after its first day),
   `"reducedMotion": true` to capture it with reduced motion (both sides
   allow motion otherwise), `"rtl": true` to lay it out right to left (the
   words stay English, so keep the punctuation of a field's value inside it:
   a browser moves a final mark to the left and GPUI's editor does not), and optional `children`: text, a nested component
   (`{"component", "props", "children"}`), or a list of them.

   `hover` and `pressed` move the pointer to the case's center — or to
   `"pointer": [x, y]` (CSS pixels from the case's top-left) to target a
   sub-control such as a row-expansion chevron — and press there; both sides
   release away from the case, so no click fires. `focus`
   draws the case alone and presses Tab once, as a user tabbing in; the case
   fails if that does not focus it. `contextmenu` right-clicks there
   (pressed and released), as a user opening a context menu. `drag` holds a
   file from outside the window there, without a drop. Unless the case
   is an overlay, what a state would bring up after a delay, such as a
   hovered button's tooltip, is on neither side: GPUI's clock stands still,
   and the web side holds the timers the state starts.
2. `tools/parity-web` renders each case with the pinned `@astryxdesign/*`
   packages in headless Chrome and walks the DOM into `web.json`.
3. `crates/parity` (`asterism-parity`) renders the same cases with gpui-asterism
   in a headless GPUI window and reads GPUI's painted scene into `gpui.json`.
   `crates/parity/src/cases.rs` and the files under `cases/` map web props to
   builders through one props struct per component. A prop the struct does not have is an error, so a
   case never passes by dropping something, and the structs' fields are
   [docs/coverage.md](../docs/coverage.md) (`coverage_is_current`).
4. The two captures are compared within the tolerances in
   `crates/parity/src/compare.rs`, and so are the two screenshots (below).

Both sides run in UTC, whatever the machine's zone, so a component that
shows today's date shows the same one.

Both sides record the same things in CSS pixels, relative to the case's
top-left corner:

- `boxes`: rect, background, per-side border widths and color, corner
  radii, in paint order. One-color gradient layers are flattened into the
  background, less a layer that only lies under the bottom border (a
  pinned Table cell's base under its divider). A two-stop linear gradient
  is written as `linear-gradient(<angle>deg, <color> <stop>%, <color>
  <stop>%)` on both sides and compared by angle, stops and colors; a box
  with any other gradient fails, to be judged by eye in the diff image. An empty
  `::before` or `::after` placed absolutely in its element (moved by a
  translation at most) is a box too, before or after the element's
  children; in a table with collapsed borders it is placed from the cell's
  laid-out padding box. One that is fully transparent paints nothing. A
  layer that lays an opaque strip over its element's bottom border and
  draws that divider again (a pinned Table cell's `::before`) hides the
  element's own: with a fill of its own it is a box with the divider, in the
  color it takes over the strip, and the element has none there; with none
  (a row at rest) it only redraws the element's divider over the element's
  base, so the element keeps it and the layer is no box. Collapsed borders
  are recorded where Chrome paints them, centered on the edge the cells
  share, so half of one lies outside its cell's own box. A row's background
  is recorded as Chrome paints it under them, cell by cell: up to the edges
  of a plain cell, and only inside the borders of one that clips its
  overflow, is positioned or is translucent (Astryx's own cells clip).
  Neighboring parts of the same height join into one box
  (`tools/parity-web/extract.test.mjs` checks all this against Chrome's
  pixels). A vertical rule
  drawn as the one side border of an
  empty box (CodeBlock's gutter divider) is compared as the filled
  rectangle it paints. On the GPUI side, a path that reaches a borderless
  box's four edges and stays within one thickness of them is that box's
  border: GPUI's own dashes are not Chrome's, so gpui-asterism strokes a
  dashed border itself. The screenshots compare the dashes.
- `shadows`: the cast rect, radii, blur (as a CSS blur radius), color, inset.
  An inset shadow is cast inside the border, from the padding box.
- `ink`: one rect and color per glyph or icon, in reading order (text lines,
  found from glyphs alone, then icons; a mark at most half a line tall, a
  comma, joins any line it overlaps). A glyph's
  rect is the device pixels its outline covers at the screenshot scale, as
  GPUI's glyph sprites are. An icon's rect is what its shapes paint: geometry
  grown by half the stroke on the web, the filled outline of each painted
  path in GPUI.
- `fonts`: the font families each side drew the case's text with, and how
  many characters each. A case whose two sides used different fonts fails,
  and so does a side that drew glyphs but recorded no font. Chrome names a
  static file's weight in its family (`JetBrains Mono Medium`), so GPUI's
  faces are named so too, or by the plain family where Chrome has no such
  face (a variable font). A fallback face, which the shaper finds rather
  than GPUI being asked for, is named by the installed family with its
  metrics and glyphs; one without Latin letters, which GPUI's loader
  refuses as a primary font, is named from its file instead. One no
  installed family or file matches keeps its `FontId`, which a web family
  never equals, so such a case fails rather than passing unnamed.
- `decorations`: a text decoration line (an underline or a line-through) and
  its color. On the web, the decorated element's rows across the in-flow
  text it shows, line by line (Chrome draws no line under an inline-block or
  an icon, nor under the ellipsis of a truncated or clamped line or the text
  it hides); in GPUI, each stroke it painted.
  GPUI's strokes for a decoration must lie on the element's rows, span its
  text to within a pixel at each end and have its color (that of the most
  opaque stroke; the others are the antialiased rows beside it). The
  screenshots compare the rest, dashes included: both sides must break the
  line off around the same letters (`text-decoration-skip-ink`). A glyph's
  ink in the screenshots is measured off the line's strokes, so a letter in
  one of its gaps is compared there too.
- `warnings`: paint the extractor cannot measure, such as pseudo-element
  content. A case with a warning fails.

Output goes to `target/parity/<component>/`:

- `report.md`: failing findings grouped by case and kind (the console prints
  the same groups), then every finding and note, per case.
- `summary.json`: the same, machine-readable.
- `<theme>-<mode>/web.json`, `gpui.json`: the captures.
- `<theme>-<mode>/gpui-<n>.png`, `web-<n>.png`: each case's screenshots; on
  the web side, the cases at rest share `web-page-<n>.png` instead, and are
  read before any case with a state, which would take their focus.
- `<theme>-<mode>/diff-<n>.png`: web, GPUI and the pixel diff side by side,
  for a case that fails or has a differing pixel.

## Reading findings

A finding names the case, theme and mode, what differs, and both values:

```text
destructive neutral-light: box <button> background: web #FFC4BEFF, gpui #C9303AFF
```

Fix the component, not the tolerance. Notes record differences that are
accepted because no port could remove them:

- GPUI rounds the width a text element measures up to a device pixel. The web
  side numbers its text elements (`run` in each glyph's `text`) and records
  each one's width, so the allowance is exactly what that rounding adds:
  `ceil(2w) / 2 - w` for a text element `w` pixels wide (with 0.02px for the
  two shapers' differences inside the ceiling). GPUI's own text element
  rounds up to a whole CSS pixel first, which is not allowed for: components
  draw text with `wrapped_text` and its variants. A box can be wider by the
  sum over the text elements side by side inside it, and a box, glyph or
  shadow can sit further right by the sum over the text elements before it
  on its row. What a painted box holds can also move as far as that rounding
  moved the box's own edges (a menu anchored to its trigger's end), and a
  box with its trigger's exact, fractional width widens as the trigger does.
  Text elements over the same span count once, by the largest
  rounding among them. Hidden text (`visibility: hidden`) is recorded too,
  as it takes its room and GPUI rounds it all the same; a hidden copy that
  only reserves a label's width (ToggleButton's semibold label) is a
  zero-height block, so it counts on the rows of the box around it.
  The screenshots let what the rounding moved move as far, even where the
  move is within the box or glyph tolerance (an icon after a label, half
  a pixel to the right) but past the half pixel the screenshots allow.
- GPUI does not grow a shadow's radii with its spread; a shadow matches when
  it uses the element's radii.
- GPUI caps each corner of a box at half the box's shorter side, where CSS
  draws a larger corner while the radii along each side fit (a stepper
  button 14.5px tall filling its column's 8px corner). A corner matches
  when the web radius is past that cap and GPUI's is at it.
- The web side measures glyphs one character at a time, so it records a
  ligature (JetBrains Mono's `--`, Outfit's `fi`) as its characters, where
  GPUI records the one glyph the font draws. Consecutive ones on a text
  element's line that one GPUI glyph spans (and no GPUI glyph spans the first
  of alone) are joined before they are counted and compared. The web side
  also records the ink of the ligatures a character may start (`ligatures`),
  which the joined one is compared by. Without it, a ligature narrower than
  its characters apart is compared by its center.
- The letters of a connected script (Playwrite US Trad) change shape with
  their neighbors, so the web side measures its words whole (`word`), and
  GPUI's glyphs are joined into the same words.
- GPUI's text system on Linux shapes each word on its own, which leaves out
  the kerning across spaces that Chrome applies. The components join the words
  of a font whose no-break space is its space (Fustat), which keeps it; other
  text lacks it. The web side measures that kerning (`kern`). A text element
  is compared with all of it or with none, whichever keeps its glyphs in line
  with Chrome's. Without it, that goes for its glyphs and the edges of the
  ink it shows in the screenshots, and it may be wider by exactly as much.
  Shaping is also cut where a line may break inside a word, as after the
  hyphen of "us-east". The web side measures the kerning there on its own
  (`split`), and GPUI's text is always compared without it, since joining
  words does not bring it back.
- Chrome rounds a font's ascent and descent to device pixels before it centers
  a line, so its baseline can sit up to a pixel from GPUI's. GPUI
  glyphs are moved onto Chrome's baseline before they are compared, and the
  note gives the largest move. A box without text whose bottom sits on a
  line's baseline beside its glyphs (a list marker's dot, aligned with
  `align-self: baseline`) moves with them: its `y` matches when GPUI's,
  moved as far, does, and the screenshots let it move as far.
- GPUI fades each primitive on its own where CSS `opacity` fades a group,
  so gpui-asterism paints what the faded group shows: a layer over another
  in the group is painted opaque, mixed with the backdrop. The web side
  records the `opacity` of each box, inset shadow, glyph and icon; a color
  that differs matches when the web color, faded over what lies behind it
  (the last unfaded opaque box under it, else the page), does. A faded box
  with a border paints the border already blended over its fill.
- GPUI paints a box's fill and then its border, each antialiased along the same
  outer edge, so a curve they share comes out heavier than the shape. Chrome
  covers it once. Where Astryx's border is the opaque color of its fill (a
  checked radio), gpui-asterism draws no border, and the report notes it. A
  border of another color, a translucent one or one over a gradient still has
  to be drawn.

## Expected failures

`parity/expected-failures.json` lists the captures that fail for a reason
only GPUI or GPUI Kit can remove. An entry names the component, the case, the
themes and modes, the reason (with its entry in
[docs/known-gaps.md](../docs/known-gaps.md)) and every finding, word for word
as `report.md` gives it:

```json
{"component": "ChatToolCalls", "case": "cut", "captures": ["matcha-light"],
 "reason": "GPUI drops the kerning after a slash (docs/known-gaps.md)",
 "findings": ["..."]}
```

Such a capture still counts as not matching, and the report marks it
`EXPECTED FAIL`. The run fails on any other finding in it, on a value that
changed, and on a listed finding that is gone, so a fixed gap has to leave the
list. Add an entry only once the cause is measured; a component's own mistake
gets fixed instead.

CI renders on lavapipe, which can round a blended color a step away from a
GPU, and so count a few pixels more or fewer. Such an entry also gives every
finding as CI's report words it, as `findings_on_lavapipe`; a capture has to
match one of the two lists whole.

## Screenshots

The structural records above miss what is only visible in the composited
result: paint order, the shape of a path inside its bounds, group opacity. So
each case's screenshots are compared too, at 2 device pixels per CSS pixel. On
a busy machine Chrome sometimes copies a page taller than its viewport before
all of it is painted, so such a screenshot counts once a second one is the same
(`tools/parity-web/shot.mjs`):

- A pixel differs when no pixel within one device pixel of it in the other
  screenshot is within 32 per channel. Edges a renderer antialiases a little
  differently do not count; a box half a CSS pixel off does.
- Text is left to the glyph checks: the two renderers rasterize the same
  glyph differently, so each glyph's area (from the web glyph ink and the
  GPUI ink paired with it, grown by a CSS pixel) is skipped. It shows gray in
  the diff image.
- Instead, each text element's areas (its mask) are measured in both
  screenshots, from their most common color, the background the text sits
  on, with colors a channel step apart counted as one: Chrome dithers a
  gradient, which spreads a background painted with one (Astryx's hover
  and pressed overlays) over several such colors. The ink's bounds (the pixels at least half as far from it as the
  strongest) must match within the glyph tolerance and a device pixel
  (1.25 CSS pixels: Chrome places glyphs at fractional positions, GPUI on
  whole device pixels), with GPUI moved onto Chrome's baseline and the text
  width allowance as for glyphs; its contrast (the strongest pixel's
  distance) within 32 per channel, or a `fuzzy` case's `maxDelta` for text
  inside its rect, where the ink's bounds are not held either (the
  screenshot may differ there within the rect's budget; the recorded
  glyphs are still compared). So a glyph that is recorded right but painted
  wrong, twice, clipped, covered or faded, still fails.
- Where a note accepts GPUI's text width rounding, the screenshots get the
  same sideways allowance (the move accepted, rounded up) inside the moved
  box or glyph's area only (a shadow's area includes its blur), and along
  the right edge when the case itself is wider. A box whose x and width
  each match while its right edge moves further, by both together, gets
  that move when the text before and inside it allows it. Everywhere else a pixel
  must match within one device pixel.
- A case passes with up to 100 differing pixels: what Chrome and GPUI
  antialias differently along curved edges stays well under that.

Each case starts on a whole pixel on both sides (the harness rounds each
case's slot up to a whole pixel), because both renderers snap paint to the
pixel grid by page position. Each screenshot spans the case's size snapped
to device pixels, as GPUI lays it out, rounded up to a whole pixel, so a
case 201.03px wide on the web and 201px in GPUI gets screenshots of one
width.

A case whose difference is a known limit declares it, as WPT reftests do,
with a `fuzzy` allowance and the reason: how many pixels may differ
(`pixels`), by how much at most (`maxDelta`, the largest channel
difference), and where (`rect`: `[x, y, width, height]` in CSS pixels
from the case's top-left corner). Outside the rect the case keeps the
undeclared budget. The diff image tints the rect blue, and the report lists
the reason whenever the case relies on it:

```json
{"name": "disabled-on", "props": {"isDisabled": true, "value": true},
 "fuzzy": {"pixels": 1300, "maxDelta": 68, "rect": [17, 1, 22, 22],
           "reason": "GPUI has no group opacity: ..."}}
```

`summary.json` records each capture's `max_delta` and `diff_bounds` (the
area its differing pixels cover, in the same units as `rect`), so an
allowance is fitted to what was measured in every theme and mode.

Captures are only comparable with the same fonts on both sides. The web side
loads the web fonts each Astryx theme ships (its `fonts.css`), and
gpui-asterism the same fonts from `asterism-fonts`. Text in no theme font (the
neutral theme's code, a character its fonts lack) falls back to an installed
font. On Linux, both sides then run with a fontconfig that sees only the
machine's Liberation and Noto fonts (`InstalledFonts` in
`xtask/src/parity.rs`: `fonts-liberation`, `fonts-noto-core`,
`fonts-noto-extra` and `fonts-noto-mono` on Debian and Ubuntu;
`ttf-liberation` and `noto-fonts` on Arch), so which font that is, and
whether an installed font passes for a bundled one of its name, does not
depend on what else a machine has. Noto's CJK fonts, packages of their own,
and its math font, whose arrows Chrome and GPUI each rank against its
symbols fonts in their own way, are left out. A capture's key covers the
bundled and installed fonts' contents, so a capture made against others is
not reused.

This is the one place where the web side is not Astryx's page as published.
The files a theme ships are subsets: they leave out characters the font itself
has, such as the `∙` before "Required", which a browser then draws with
whatever sans-serif the machine has. `asterism-fonts` has the whole fonts, so
gpui-asterism draws those characters in the theme's font. The harness adds the
same whole files under Astryx's (`wholeFonts` in `run.mjs`), for those
characters only.

Chrome runs at a real scale of 2 (`--force-device-scale-factor`): DevTools'
emulation of one lays out as a 1x screen does in places, with borders in whole
CSS pixels. On Linux it also runs with font hinting off (`unhinted` in
`run.mjs`). Hinting bends letters to the pixel grid as the machine's
fontconfig asks, so captures would change from one machine to the next.

The `fonts` field of each case
records what each side used: on the web, Chrome's fonts for every element
whose text shows; in GPUI, the fonts of every line shaped while the case is
drawn alone in a frame after one that draws nothing (GPUI reshapes a line only
when its layout cache misses). GPUI shapes hidden text too, so a font only it
used passes when the web side laid hidden text out with it (`laidOut`).

Both sides report a box cut down to what an ancestor's overflow clip lets
show, with the border widths that show, so a fill slid partly out of its
track compares by its visible part, and a table cell scrolled partly out
of view keeps only the dividers left in view.
A glyph counts when more than a device pixel of its ink shows inside its
clip and the case's screenshot. Glyphs that show nothing on the web, under
an opaque box painted after them (a TabList's scroll arrow) or in the
transparent edge of a `mask-image` (`hidden` in the web capture), are left
out of both sides' ink and to the screenshots, as either side may keep a
sliver of one. Each side marks a glyph under an opaque box from its own
paint order (`covered`: the web capture's document order, GPUI's draw
order), so a label painted on that box's own fill (a button over table
text) is still compared. GPUI has no masks; the gradients gpui-asterism
paints over a masked element's faded edge, within its box to the nearest
device pixel, are compared in the screenshots
alone. Text a mask reaches can run out gradually, so an edge of its ink also
matches where the two sides' edges meet when read two channel steps (the
color tolerance) either side of half its contrast; a letter missing there
still fails. On a steep fade its strongest pixel also depends on the column
it falls in, which half a device pixel changes, so its contrast may match
instead once each pixel's is divided by what the mask lets through there
(`stops` in the web capture); a letter GPUI does not fade, or draws too
faint, still fails. A GPUI quad whose color rounds to zero alpha in 8 bits paints
nothing and is not recorded (a hidden text caret is one). Chrome draws a
text area's resize grip outside the DOM, where the web side cannot record
it; GPUI's side leaves the grip's paths (in its ink, `is_grip_ink`) out of
the records too, and the screenshots still compare them.

Each theme is drawn anew in the browser, after its fonts load, as GPUI
draws it: a component that measures its text as it mounts (a TabList
scrolling its selected tab into view) sees the text it shows.

## Overlay cases

A case with `"overlay": true` opens something over the page, such as an open
`Popover`. Such a case is captured differently on both sides:

- It is drawn alone, in a viewport of 1000 by 800 CSS pixels (`VIEWPORT` in
  `crates/parity/src/format.rs`, the viewport `run.mjs` gives Chrome), with
  its top-left corner at the page padding or at `"at": [x, y]`, to give the
  overlay room on a side. The other cases are drawn without it, so no other
  case covers it and opening it dismisses no other popover.
- On the web, an open popover or modal dialog paints in the top layer: the
  walker records it after the rest of the case, out of reach of its
  ancestors' overflow clips and opacity. In GPUI, the popup paints after the
  page (deferred), and everything the page paints but its background is the
  case's.
- GPUI draws the case for two frames before capturing it, because a popup
  shows its content from the frame after it measures its trigger.
- The screenshot covers the case and every box and ink it records, out to
  whole pixels, grown by the margin but never past the page's top or left
  edge, where Chrome cannot start a screenshot (a dialog `position`ed at
  the window's edge); see `overlay_shot` in `format.rs`, and
  `captureRect` in `run.mjs`. Each side records where its screenshot
  starts (`shotOrigin`, from the case's corner), and the comparison maps
  CSS pixels into the screenshots from the web side's. Chrome can place an
  overlay at a fractional position, so the origins can differ by a whole
  pixel; GPUI's screenshot is then redrawn over the web's area. Origins
  more than a pixel apart mean the overlay opened somewhere else, which is
  a finding.
- A popover opened by a click takes focus without a focus ring. On the web,
  focus first moves by a pointer click to a throwaway button before the case
  renders, as Chrome would otherwise ring the focus the popover takes; GPUI
  shows a ring only after keyboard input. An overlay case with a `state`
  opens its overlay through the state and its `keys` instead (`focus` and
  `ArrowDown` on a menu's trigger), and is captured once it has settled.

Element-valued props, such as a Popover's `content`, are written as children
are: a `{"component", "props", "children"}` object. A prop Astryx takes as a
step of its spacing scale (a Layout's or a Dialog's `padding`) is written as
the step, and read as a `SpacingStep` (`Step` in `cases/values.rs`).

## Astryx contracts

`parity/contracts.json` is what Astryx documents for each of its components:
props with their TypeScript type, default and first sentence, and theme
targets, from the `.doc.mjs` files the pinned `@astryxdesign/core` ships.
`cargo xtask export-tokens` writes it and CI checks it. `cargo xtask astryx
<Component>` prints one, with how many cases exercise each prop. The
`options_match_astryx_contracts` test in `cases.rs` checks that every option
enum offers exactly the values Astryx documents.

## Theme rules read

A theme rule can restyle something the web paints nowhere visible (a radius
on a wrapper with no fill), so parity cannot show that gpui-asterism ignores
it. The `every_theme_rule_is_read` test in `crates/parity/src/audit.rs`
renders every case in every theme and mode with the tokens crate's `audit`
feature recording each rule property a component asks for; a
`contextmenu` case, which no prop opens, is right-clicked in a window of
its own. It fails when a
ported theme target has an exported rule nobody reads, unless `IGNORED`
there lists it with the reason. The ported targets are the generated
`Component` enum: `cargo xtask tokens` takes them from `contracts.json` for
the components with cases, plus the ones they render inside (`COMPOSED` and
`UNLISTED_TARGETS` in `xtask/src/tokens/mod.rs`), and generates rules for
those alone. It writes
`parity/theme-reads.json`, which `cargo xtask astryx <Component>` prints
under the theme targets; after a change, `cargo xtask refresh` rewrites it.
