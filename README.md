# gpui-astryx

A Rust UI component library for native desktop apps, built on
[GPUI](https://gpui.rs): [Astryx](https://github.com/meta/astryx), Meta's open
source design system, ported to GPUI. No webview and no HTML.

> Unofficial. Not affiliated with or endorsed by Meta. Astryx is MIT licensed
> by Meta Platforms, Inc.; see [NOTICE](NOTICE).

![Gallery previews of Badge, Banner, Token, ButtonGroup, SegmentedControl, AlertDialog, FieldStatus, Kbd and Collapsible](docs/components-light.png)

- **More than 70 [components](#components)**: buttons, text inputs,
  selectors, checkboxes and switches, tables, tabs, dialogs, drawers, popovers,
  dropdown and context menus, tooltips, toasts, steppers, pagination and more.
- **8 themes, light and dark**: astryx, butter, chocolate, gothic, matcha,
  neutral, stone and y2k. Values are resolved by Astryx core's own resolver, so
  colors, spacing, radii, type and shadows match the web.
- **Checked against the original**: a [parity tool](parity/README.md) renders
  components with Astryx web and with GPUI, then compares what they paint.
- **Linux, macOS and Windows**, all tested in CI.

Try the gallery:

```sh
git clone https://github.com/MaelTtt/gpui-astryx
cd gpui-astryx
cargo run
```

On Linux, install the build dependencies listed in the
[CI workflow](.github/workflows/ci.yml) first.

![Gallery previews of Toast, Drawer, Spinner, DropdownMenu, CommentPin and Popover in dark mode](docs/components-dark.png)

## Usage

```rust
use gpui_astryx::*;

struct Hello;

impl Render for Hello {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size_full()
            .astryx_page(cx)
            .p_4()
            .gap_2()
            .child(Heading::new(1, "Hello"))
            .child(Button::new("go", "Let's go").variant(ButtonVariant::Primary))
    }
}

fn main() {
    gpui_astryx::application().run(|cx| {
        gpui_astryx::init(cx);
        gpui_astryx::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Hello))
            .expect("failed to open window");
    });
}
```

```toml
[dependencies]
gpui-astryx = { git = "https://github.com/maelttt/gpui-astryx" }
```

`gpui-astryx` is the only dependency an app needs: GPUI is re-exported at the
root through [GPUI Kit](https://gpui-kit.com), which pins a matching GPUI
release.

## Gallery

Laid out like the Astryx website: a Components page (a searchable sidebar,
an overview of live previews by category, and a page per component with its
usage), a Templates page with full-page examples (a store dashboard and a
sign-in form), and a Themes page to [make a theme](#your-own-theme-in-the-gallery).

```sh
cargo run                                   # Components page, theme picker, mode switch
cargo run -- --theme matcha --mode dark
cargo run -- --page components/Button       # or templates, templates/dashboard, templates/login, themes
```

The `driver` feature (GPUI Kit's, also a feature of `gpui-astryx` for apps)
drives the real window from a script in debug builds: clicks, keys, scrolling
and element queries by role or label. Its screenshots and recordings do not
work on Linux, where GPUI cannot read a window back; `cargo xtask shot`
renders without a window instead.

```sh
printf 'wait 500\nfind role:button\nquit\n' |
  GPUI_KIT_DRIVER=stdin cargo run --features driver -- --page components/Dialog
```

## Performance

`cargo xtask bench` times the frames of `crates/bench`: scrolling, hovering
and switching the theme of the gallery, scrolling a list and a table of 500
rows, and typing in a form. Each frame sends one input the way the platform
does and draws what it asks for, in a release build and without a window, so
it measures the work in a frame, not when the frame reaches the screen.

```sh
cargo xtask bench                    # every scenario
cargo xtask bench overview_swipe     # only these scenarios
cargo xtask bench --check            # fail if frames do over 10% more work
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
| `spinner_idle` | turns a `Spinner` above a `List` of 40 items | 0.05 ms |
| `form_typing` | types or deletes a character | 0.5 ms |

A frame rebuilds everything in its view, whatever changed, so most animations
cost as much as scrolling, and `List` and `Table` build every row, on screen
or not. Give a long `List` its rows through `virtual_items` instead, and a long
`Table` through `virtual_rows`: they build only those in view, so their length
no longer matters. Two animations are cheaper: the window turns a `Spinner` in
the scene it already has, without rebuilding the view (except under reduced
motion, where GPUI would hold it still and Astryx only slows it down), and a
`Skeleton` rebuilds its view only when its opacity steps, at most 60 times a
second however many there are. Put what seldom changes in a view of its own and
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
timed run shows.

## Components

| Component | Astryx options |
| --- | --- |
| `Button` | primary, secondary, ghost, destructive; sm, md, lg; elevation; selected; loading; click action, interruptible; icon, icon-only; end content; tooltip; link; children; a label that ends in an ellipsis when the button is narrower |
| `IconButton` | primary, secondary, ghost, destructive; sm, md, lg; elevation; selected; loading; click action, interruptible; label as accessible name; tooltip; link |
| `ToggleButton`, `ToggleButtonGroup` | a ghost button that stays pressed: pressed overlay and semibold label with its width held, pressed icon; sm, md, lg; elevation; disabled; loading; pressed-change action shown optimistically and interruptible; tooltip. A group of toggles with values, single (pressing the pressed one releases it) or multiple, horizontal (wrapping) or vertical, size and disabled handed to its toggles, accessible label |
| `ButtonGroup` | buttons and icon buttons joined in a row or column, rounding the group's outer corners with a divider between members (on-accent between solid ones); sm, md, lg handed to its buttons; elevation lifting the group as one surface; disabled; a button in a tooltip or a menu trigger joins too; arrow keys between its buttons; accessible label |
| `Spinner` | sm, md, lg, xl; default, on media, subtle, inherit shades; visible or accessible-only label |
| `Text` | body, large, label, supporting, code, display 1-3; primary, secondary, disabled, accent, inherit; size 4xs-4xl, weight, justify, max lines, strikethrough, tabular numbers; [selectable](#selectable-text) |
| `Heading` | levels 1-6; display 1-3 types; primary, secondary, disabled, accent, inherit; weight, justify, max lines, strikethrough; [selectable](#selectable-text) |
| `Link` | a URL opened with the platform, a click action, or both; underlined on hover or always; pressed overlay; disabled; external links with an icon and a translated "opens in new tab" name; accessible label; tooltip; standalone or inside a run of text; `Text` roles, sizes, weights and colors; max lines, the underline running to the ellipsis |
| `Badge` | neutral, info, success, warning, error, nine hues; icon |
| `Token` | default and ten hues; sm, md, lg; icon; end content; hidden label; remove button named "Remove {label}" with its own focus outline and a hit area past its circle; an action (`on_click`) or a link (`href`, middle click opens it) that tints on hover and press, takes focus as one control and shows the outline around the token, while its remove button and controls in its end content keep their clicks; disabled fades the token as one group and keeps its tab stops; long labels end in an ellipsis |
| `FieldStatus` | error, warning, success; attached (reaching up behind the control above it, lower corners rounded) or detached (rounded, with a leading status icon); long messages wrap |
| `NavIcon` | any icon element in an accent circle the size of a medium element, drawn in the on-accent color; round in every theme |
| `Breadcrumbs` | default or supporting type; links (URL or click handler, secondary, underlined on hover), the current page semibold; custom text separator; start icons; an item menu (a chevron, a `DropdownMenu` below it, small rows in a supporting trail); a navigation landmark named "Breadcrumb" |
| `Outline` | a table of contents: heading links indented by level (h1 and h2 share the first indent, h5 and h6 the fourth), cut with an ellipsis; the active one semibold in the primary color, with a bar sliding to it along the track; hover and pressed overlays; default and compact density; controlled (`active_id`) or following a scroll container's headings (`scroll_handle`, `OutlineItem::target`), the last heading past its top (plus `offset`) active, the last item at the end of the scroll; a click or Enter scrolls its heading there (`scroll_on_click`), reporting navigate start and end; a navigation landmark named "Table of contents" |
| `Stepper`, `Step` | progress through a sequence: each step completed, current or not started from the active step; separated bars or indicators on one connector track; horizontal or vertical; compact, balanced and spacious density, per step too; indicators as a check, a ring, a number, none or any element; accent, success, warning and error statuses (status glyphs on reached steps); descriptions, a translated "Optional" marker, end content and content under the step (vertical, or the current step's when horizontal); disabled steps; clickable steps named "Go to step {n}" with their status; the fill growing along the track to a step forward, landing at once otherwise (and under reduced motion); a horizontal stepper narrower than its minimum step width collapses to the track and the current step's label, between previous and next buttons that skip disabled steps, or to the label alone or the bare track; a list named by its label |
| `Citation` | label chip (title ellipsized, optional icon or image in a circle) or numbered badge; linked (hover overlay, opens its URL) or inert, with Astryx's blocked URL schemes left inert; named "Citation {number}: {title}" |
| `StatusDot` | success, warning, error, accent, neutral; pulsing (held still under reduced motion); accessible label; tooltip; icon |
| `Toast`, `ToastViewport` | info and error cards on the inverted surfaces, their content in the colors that read best on them; end content centered on the first line beside a translated close button; custom content with a dismiss callback; auto-hide (info by default) after a duration, held while hovered, focused or the window is in the background, resuming with at least a second left; `show_toast` with a handle to dismiss, an id that overwrites in place or is ignored, and a hide callback with the reason; a viewport stacking up to a set number in any corner (start and end follow the layout direction), newest nearest the edge, with insets for floating bars, cards fading and sliding in and out as their rows open and fold; F6 moves focus to the newest toast's first control and back once the last one goes; a "Notifications" region, cards with alert or status roles |
| `Skeleton` | width, height (filling its container by default); none, radius 0-4 and rounded; pulse staggered by index (held still under reduced motion) |
| `AspectRatio` | ratio of the container's width; content at the top left, centered, or stretched to fill (cover, contain); clips |
| `Center` | both, horizontal, vertical axis; width, height, max width, min height; padding per edge, axis or all |
| `EmptyState` | title, description, icon, actions; default and compact (actions stacked); the Table's default empty state |
| `Code` | primary, secondary, inherited color; code size or inherited size and line height |
| `CodeBlock` | read-only code in the theme's syntax colors (JSON and Rust), selected with the pointer without its line numbers; a title and language header, a copy button that confirms the copy and announces it, your own controls beside it; line numbers from any start, marked lines, wrapping, a height it scrolls past with the pointer or keys; two sizes, on its own card or as a section of another |
| `Blockquote` | text or elements beside an emphasized rule; cite as text or an element |
| `Kbd` | shortcut strings joined by `+`; mod, ctrl, alt, shift, meta (⌘ ⌃ ⌥ ⇧ on macOS, Ctrl, Alt, Shift, Win elsewhere); enter, backspace, tab, escape, arrows, plus |
| `Avatar`, `AvatarStatusDot` | xsm, sm, md, lg, xl or pixel sizes; circle, rounded, square; image with fallback image, initials from the name or a person icon; success, neutral, error status dot with icon and label, sized to the avatar; name tooltip; link; click |
| `AvatarGroup`, `AvatarGroupOverflow` | overlapping avatars in a surface ring, the group's size and shape winning over each avatar's; "+N" count growing into a pill, custom content, clickable; arrow keys between clickable faces |
| `Thumbnail` | a 64px square image from a URL, asset path or in-memory image; a pulsing skeleton while it loads, an image placeholder when empty or when the image fails; an uploading scrim with a spinner over the image; open on a click, Enter or Space; a remove button in the corner on a scrim, shown on hover and focus or always, its click kept apart from opening; hover and press tint; focus outline around the image; disabled dims it and keeps its tab stops; label as tooltip, named by label and alt (a translated "Thumbnail" otherwise) |
| `CommentPin`, `CommentUser` | sm, md, lg speech-bubble pins with a square bottom-start anchor corner; the lead participant, or for a group up to three distinct participant circles (two and an ellipsis past three) and the thread total; an accent unread dot; a 2px accent highlight ring kept outside the pin with its elevation; hover and press tint; label as accessible name and tooltip; disabled dims and keeps its tab stop |
| `Card` | default, transparent, muted, ten hues; elevation; padding |
| `ClickableCard` | one action or link target: a click on the surface, Enter or Space; a click on a control inside keeps to that control; middle click opens the link; blocked URL schemes; hover and press tint, the default variant's border emphasizing on hover; focus outline around the card; disabled keeps its tab stop; Card's variants, elevation, padding and sizing |
| `SelectableCard` | controlled selection toggled by a click on the surface, Space or Enter, announced as a checkbox; a click on a control inside keeps to that control; a 2px inset ring and border in the accent color, or a hue variant's border color, composing with the elevation; hover and press tint; focus outline around the card; disabled keeps its tab stop; Card's variants, elevation, padding and sizing; a `value` makes it a member of the enclosing `SelectableCardGroup` |
| `SelectableCardGroup` | controlled single (radio cards: one tab stop, arrow keys move and choose, wrapping), single clearable (a click or Space on the chosen card clears it) or multiple (checkbox cards, the newest choice last) selection over its `SelectableCard`s; horizontal (wrapping) or vertical; label, hidden label, description; disabled group keeps its tab stops; a member outside a group is inert |
| `Section` | section, transparent, muted; dividers on any side; padding, per axis or per edge, handed down to nested sections; width, height, max width, min height; reaches the enclosing `Card`'s edges, clipped to its corners |
| `Toolbar` | start, center and end lanes (the center stays centered between uneven sides); sm, md, lg handed to its buttons; gap; horizontal, vertical; section, transparent, muted; dividers; wraps when narrow; ghost buttons, tab lists and tabs pulled into the padding at its edges; arrow keys move between its controls and wrap; accessible label |
| `Layout`, `LayoutHeader`, `LayoutContent`, `LayoutFooter`, `LayoutPanel` | header, start panel, content, end panel, footer; fill or auto height; regions inset by the enclosing `Card` or `Dialog`'s padding, reaching its edges; dividers, per region or by default; content width; padding, header's bottom padding; panel width or a `Resizable` region's size, the collapsed panel handing focus to its handle; scrolling content and panels, named for screen readers when they overflow; region roles and labels |
| `Resizable`, `ResizeHandle` | controlled size and collapsed state; min, max, collapsible with a collapsed size, snap points; horizontal, vertical; inline or overlay handle; reversed (a pane after its handle); divider line; grab pill at the start, end or center, or on the content side, always shown or on hover, focus and drag; disabled; a press drags at once, an open pane stops at its minimum and collapses on release below the collapsed size; arrows step 10px (50px with Shift) or to the next snap point, Home and End go to the bounds, Enter and double-click collapse and open; separator role with value, bounds and a "Collapsed" value text |
| `Divider` | horizontal, vertical; subtle, strong; label; full bleed through a `Card` or `Dialog`'s padding |
| `Stack`, `HStack`, `VStack`, `StackItem` | horizontal, vertical; gap; padding, per axis or per edge; horizontal and vertical alignment (or main and cross axis), with between, around, evenly and stretch; no wrap, wrap, wrap reverse; scrollable; items sized static or fill, aligning themselves, scrollable |
| `Grid`, `GridSpan` | a number of equal columns, or responsive columns of a minimum width (fill or fit, with a cap) counted in the grid's width; gap, row and column gaps; fixed row height for masonry; items aligned and justified in their cells; spans over columns, every column or rows |
| `Collapsible`, `CollapsibleGroup` | controlled or uncontrolled; label or composed trigger; chevron at start or end, turning as it opens (at once under reduced motion); disabled; groups that keep one item or several open, controlled or uncontrolled, with dividers, compact, balanced or spacious density and a chevron position each item can override; unvalued items opening on their own |
| `Switch` | controlled; sm, md; disabled, disabled message tooltip; hidden label; label before or after the switch, side by side or spread to the field's ends; description; label icon; label tooltip; optional, required marker; error, warning, success status with message; loading spinner in the thumb (no toggling while busy); width; focus and blur callbacks; a press on the track, label or description toggles it, one on the info button does not |
| `Checkbox` | controlled; checked, indeterminate; sm, md; disabled, disabled message tooltip; hidden label; description; label icon; optional, required marker; error, warning, success status with message; loading spinner in place of the mark; read-only; width; focus and blur callbacks; a press on the box, label or description toggles it |
| `CheckboxList` | controlled values, or each item's own checked or mixed state with `on_check` (a select-all row); a press anywhere on a row toggles it while a control in the row keeps its click; the checkbox is the row's one tab stop and the row rings with it; a checked row takes the accent-muted fill and the theme's selected-row colors; compact, balanced and spacious density (compact rows have small checkboxes); dividers; description and end content per item; item alignment; disabled and loading items; disabled group with a reason tooltip keeping its tab stops; read-only; optional, required marker; status message; hidden label; width |
| `RadioList` | controlled; options with descriptions, start and end content, center, start or first-line alignment; vertical, horizontal; sm, md; disabled group or option; disabled message tooltip; group description; hidden label; label tooltip; optional, required marker; error, warning, success status with message; width; one Tab stop, arrow keys pick |
| `SegmentedControl` | controlled; sm, md, lg; hug, fill; icons, icon-only segments; disabled group or segment; disabled message tooltip; one Tab stop, arrow keys pick, with a "← → to navigate" hint on the first keyboard entry; the selection slides between segments (reduced motion moves it at once) |
| `TabList`, `Tab` | controlled; sm, md, lg; hug, fill; divider; icons, selected icons, end content, icon-only tabs; disabled tab; the underline and label color fade to the new tab; arrow keys, Home and End move between tabs, with a "← → to navigate" hint on the first keyboard entry; tabs that do not fit scroll, with faded edges and arrows that page smoothly, and the selected or focused tab scrolls into view; the end labels on the content line of the container around the list (`TabListEdge`: outset at both edges, the start or the end, or bleed, where the divider reaches the container's edges too); an overflow menu (`TabMenu`) among the tabs, whose trigger takes the picked option's label and underline, with arrow keys, Home, End, Enter, Space, Escape and Tab in the menu and focus back on the trigger when it closes |
| `ProgressBar` | value, max; accent, success, warning, error, neutral; value label with custom format; indeterminate (reduced motion pulses); disabled; hidden label; marks colored by what they sit on, which take Tab focus and show their label in a tooltip |
| `TextInput` | controlled; placeholder; description; sm, md, lg; disabled, read-only, disabled message; password (masked); start icon; clear button; loading spinner; optional, required marker; error, warning, success status with message, attached, detached or in a tooltip; width; hidden label; label tooltip; on Enter; autofocus; touch-keyboard Enter hint, capitalization, autocorrect |
| `Popover` | controlled or uncontrolled; above, below, start, end; start, center, end alignment; flips, slides and stays inside the window, scrolling content taller than it; at least the trigger's width, or a fixed width; padding; light dismiss; Escape closes; focus moves in and back |
| `Tooltip` | controlled or uncontrolled; above, below, start, end; start, center, end alignment; flips and stays inside the window; show and hide delays; opens on hover and keyboard focus (or hover only), hides on press and Escape; disabled; text triggers with a dashed underline |
| `HoverCard` | richer content on the surface color with the medium shadow; controlled or uncontrolled; above, below, start, end; start, center, end alignment; flips and stays inside the window; show and hide delays (300 and 200 ms), the pointer free to move onto the card; opens on hover and on focus (or hover only), stays open on press, hides on Escape; disabled; text triggers with a dashed underline |
| `InfoTip` | xsm, sm, md, lg; help previewed on hover and keyboard focus, pinned open by a click, Enter or Space, closed by a second press, Escape, a press outside or focus leaving; accessible label (a translated "More information" by default); as a field's label tooltip |
| `Dialog`, `DialogHeader` | controlled; standard, fullscreen; required, form, info purposes (what may dismiss it); width, max height; padding; position from the window's edges; inline preview; header with subtitle, start and end content, end content edge compensation, close button, divider; composes with `Layout` (header, scrolling content, footer); slides in from the control that opened it; focus moves in, is trapped and comes back; Enter goes to the focused control and never closes it |
| `AlertDialog` | a confirmation over a form-purpose `Dialog`: title in the heading font, secondary description, ghost Cancel and an action (destructive by default, or any button variant) with its loading state; Cancel takes focus on opening; Cancel and Escape report closing, the backdrop does not, and the action leaves closing to its handler; on a window up to 640px wide the actions stack, the action above Cancel; width; inline preview; announced as an alert dialog named by its title and described by its description |
| `CommandPalette`, `CommandPaletteInput`, `CommandPaletteList`, `CommandPaletteGroup`, `CommandPaletteItem`, `CommandPaletteEmpty`, `CommandPaletteFooter` | a controlled `Dialog` that searches commands as you type; a fixed list of items, found by label or keywords, or a search of your own (`SearchSource`) whose older answers are dropped, with the last results narrowing meanwhile and a spinner once it takes 150 ms; items under group headings; a chosen value, marked and highlighted on opening; Up, Down, Page Up and Page Down move the highlight and scroll to it, hover moves it too, Enter or a click picks and closes; custom item content; texts for nothing found and nothing typed; the search field's placeholder, label and end content; key hints or your own footer; width, max height; inline preview; result counts announced |
| `Drawer`, `DrawerHeader` | controlled; a full-height panel from the end or start edge (mirrored right to left), sliding in and out; width (400 by default, never wider than the window; on a window up to 640px wide it leaves 56px of the page showing, or fills it); padding; with a scrim it is modal (focus moves in, is trapped and comes back), without one the page stays usable and focus stays put; required, form, info purposes (what may dismiss it), as `Dialog`; a scrolling content area that `Section` and `Layout` reach the edges of; header as `DialogHeader`, composing with `Layout`; announced as a dialog (an alert dialog when modal and required) named by its label |
| `DropdownMenu` | controlled or uncontrolled; a `Button` or any trigger, with or without a chevron; items with icons, descriptions, end content, links, destructive and disabled; checkbox items; radio groups; titled groups; dividers; submenus that fly out (with hover intent and a safe triangle toward the flyout) or drill in with a Back row; a header and footer around the rows; a trigger click callback; sm, md, lg from the trigger; menu width, max height; above, below, start, end; start, center, end alignment; flips and stays inside the window; arrow keys, Home, End and typeahead move between rows, hover follows the pointer; Enter, Space or a click activates; Escape and Tab close and focus goes back to the trigger |
| `ContextMenu` | a `DropdownMenu`'s rows, opened by a right-click below and after the pointer (flipped at the window's edges, following the trigger as it moves), or by Shift-F10 or the Menu key at the trigger's bottom-start corner; a right-click while open opens it again at the pointer; the first row takes focus; the trigger area styled as any element; rows as children-style entries (items, dividers, groups, checkbox and radio rows, submenus); sm, md, lg rows; menu width (160 by default); a label ("Context menu" by default); disabled; open-change callback |
| `MoreMenu` | a `DropdownMenu` behind a ghost, icon-only three-dot button with a "More options" name and tooltip; trigger variant, sm, md, lg (or the surrounding size), custom icon, disabled; placement and alignment; controlled or uncontrolled |
| `Overlay` | content over media on a scrim; shown always, on hover or focus, on focus, or controlled; dark, light or no scrim, with the content drawn for the scrim's surface; over the whole media or as a strip along the top or bottom that slides in; start, center, end alignment; fades on Astryx's timing; corner radius to clip to |
| `MediaTheme` | content drawn for a dark or light surface: the theme's dark or light tokens with its on-dark or on-light overrides, text in the surface's primary color; off; auto takes its fallback side |
| `FormLayout` | fields stacked (the default), in a row of equal columns, or beside their labels in a shared label column that puts labels back above the controls in a viewport 480px wide or less; a default optionality that marks only the fields that differ from it; nests |
| `InputGroup`, `InputGroupText` | a text or number input joined with text cells and button addons in one row: only the row's outer corners rounded, each member's start border over the one before it; the group's label, description, optional or required marker, info button and detached status message; sm, md, lg for the members that set no size; disabled dims the row and disables its members |
| `ScrollableArea` | a viewport scrolling along the inline axis, the block axis or both, sized by width, height, max width and min height; content padding on the spacing scale per edge, which full-bleed children inside reach past; full bleed past its own container's padding; a tab stop named by its label, with the focus outline, only while its content overflows, scrolled by arrow, Page, Space, Home and End keys; group or region role |
| `MetadataList`, `MetadataListItem` | labeled values, each with an optional icon, labels above or beside their values in a shared label column of a fixed or the widest label's width; one column, a set number of columns, or as many columns at least 280px wide as fit; a wrapping row of stacked items; values meeting their labels on the first line's baseline; a title; past a maximum number of items a Show more / Show less toggle |
| `Selector`, `SelectorOption` | controlled; input, secondary and ghost triggers; sm, md, lg; sections, dividers, disabled options, descriptions (stacked or inline), icons and end content; check mark at start or end; live search filtering; clear button and Backspace/Delete clear; loading spinner; disabled message tooltip; optional, required, description, label tooltip and hidden label; attached, detached and tooltip validation status; arrow keys, Home, End, PageUp, PageDown and typeahead while open or closed |
| `MultiSelector` | controlled; `Selector`'s triggers, sizes, options, sections, field labels and validation status, with a checkbox on each row at the start or end; the value shown as a count, as labels joined for the locale, as badges with an overflow count, or through your own format; select all, mixed when only some are selected, leaving disabled options alone; live search; creating an option from what was typed; clear button and Backspace/Delete clear; the list stays open while picking, and lists the selected options first the next time it opens; the same keys and typeahead as `Selector` |
| `Timer` | the time since mount or since an operation began, in compact units in the locale's words (seconds, then minutes and seconds, then hours and minutes) or as a stopwatch clock; a start time still ahead reads zero; redraws only when its text changes; tabular digits; Astryx's text types, sizes, colors and weights |
| `Timestamp` | an instant as relative time (long or short words), a date, a time, both, or ISO-like system text, in the locale's patterns and a chosen IANA zone with its name optionally shown; auto switches from relative to date and time past a threshold (7 days by default); live relative text refreshed every second, 30 seconds, minute or 5 minutes as it ages; a link; a hover and focus card with the full date, or rows of zones and formats, labels and per-row copy buttons that confirm the copy and announce it; relative text named by its words and the full date with the zone spelled out; Astryx's text types, sizes, colors and weights |
| `TextArea` | controlled; rows; placeholder; description; sm, md, lg; disabled, read-only, disabled message; start icon; loading spinner; character counter with max length (graphemes, over-limit warning); optional, required marker; error, warning, success status with message, attached, detached or in a tooltip; width; hidden label; label tooltip; vertical resize grip (Chrome's, down to one row); Tab moves focus; autofocus; focus, blur and paste callbacks; touch-keyboard Enter hint, capitalization, autocorrect |
| `NumberInput` | controlled; typed text stays a draft until Enter or blur, read in the locale's way of writing numbers (grouping, decimal comma, other digit scripts, accounting negatives, exponents); clamps to min and max; integer only; text that is no number stays, marked "Invalid number", with an entry error callback; step on the grid from min with Up and Down, the wheel over the focused field, and steppers that repeat while held and commit once on release; units; formatted value at rest; clear button; start icon; sm, md, lg; disabled, read-only, disabled message; optional, required marker; error, warning, success status with message, attached, detached or in a tooltip; width; hidden label; label icon; label tooltip; on Enter, focus and blur; autofocus |
| `Calendar` | controlled; picks a date or a range, in either order, with the range under way previewed under the pointer; one month or two; first and last date, your own date constraints, shortest and longest range; the month shown reported and optionally controlled, or set from outside through a `CalendarHandle`; days of the months around it, ISO week numbers, six rows or only those needed, any first day of the week; month, weekday and day names in the locale; each month is one tab stop, with arrow keys, Home, End, Page Up and Page Down (Shift for a year) passing over disabled days, and Escape letting go of a range's first day; picks and month changes are announced |
| `DateRangeInput`, `DateRangePreset` | controlled; a button that shows the range the way the locale writes dates, without the years while both are this one, and opens a calendar in a popover; the second day picked reports the range and closes it; presets beside the calendar, or above it in a narrow window; first and last date, shortest and longest range and your own date constraints; one month or two, any first day of the week; clear button; loading spinner; sm, md, lg; disabled, disabled message; optional, required marker; error, warning, success status with message, attached, detached or in a tooltip; width; hidden label; label tooltip |
| `DateInput` | controlled; typed text is read the way the locale writes dates (field order, month names, other digit scripts, two-digit years) and reported once it says a whole date, or on Enter or blur; a calendar in a popover, opened from the text, its button, Down or Alt+Down, which follows a typed date; long, short, weekday and ISO formats, or your own; first and last date and your own date constraints; text it rejects stays, with a message saying why, shown at once or on Enter or blur, and an entry error callback; one month or two, any first day of the week; clear button; loading spinner; sm, md, lg; disabled, disabled message; optional, required marker; error, warning, success status with message, attached, detached or in a tooltip; width; hidden label; label tooltip; focus and blur callbacks |
| `TimeInput` | controlled; typed text is read the way the locale writes times or as English does ("2:30 pm", "1430", "2pm") and reported as it is typed; Up and Down step it by your own number of minutes, around midnight, and the time stepped to is announced; 12 or 24 hours, by default the locale's; seconds; first and last time; text it rejects stays, with a message, shown at once or on Enter or blur, and an entry error callback; clear button; loading spinner; sm, md, lg; disabled, disabled message; optional, required marker; error, warning, success status with message, attached, detached or in a tooltip; width; hidden label; label tooltip; focus and blur callbacks |
| `DateTimeInput` | controlled; a date typed as in `DateInput`, with a calendar in a popover, beside a time typed and stepped as in `TimeInput`, under it where the two do not fit; a list of preset times at your own interval, opened by a press on the time or Alt+Down, that Up, Down, Home, End, Enter and the pointer pick from while focus stays in the text, and that follows a typed time without limiting it; a first date takes the time it is, and a new one keeps the time, moved into the bounds; first and last date and time, each time bounding its own day, and your own date constraints; 12 or 24 hours, seconds; a rejected date or time stays, with a message, shown at once or on Enter or blur, and an entry error callback for the date; one month or two, any first day of the week; clear button; loading spinner; sm, md, lg; disabled, disabled message; optional, required marker; error, warning, success status with message; width; hidden label; label tooltip |
| `Pagination` | controlled; pages (with ellipses and sibling count), count, compact, dots (a radio group the arrow keys move), input (a page box that commits on Enter or blur) and arrows-only variants; total items with page size, total pages, or `has_more` for cursor pagination; first and last buttons; multi-page step, named for screen readers; page-size selector that goes back to page 1; sm, md; disabled; landmark label |
| `List`, `ListItem` | compact, balanced, spacious density; dividers; edge (flush rows); text or element header; disc, decimal and custom markers with a start number; rows with descriptions, start and end content, center, start and first-line alignment; links, clickable, selected and disabled rows; reorderable rows (`Reorderable`) with a handle that a mouse drags, showing an insertion line, or that Enter, Space or a click puts in reorder mode, where the arrow keys move the row and a hint offers the same moves; rows that stay put; long lists that build only the rows in view (`virtual_items`) |
| `TreeList`, `TreeListItem` | nested rows that expand and collapse, by their data at first and then by the user; compact, balanced, spacious density; guide lines from parents to children, or none; text or element header; rows with descriptions, start and end content; links, clickable, selected and disabled rows, whose chevron alone expands them when a click does something else; one tab stop, starting on the selected row, with arrow keys, Home, End and typed letters between rows, Right and Left to expand and collapse, Enter and Space to run a row's action; focus moves to a row whose collapse hides it |
| `Table`, `TableHeader`, `TableBody`, `TableFooter`, `TableRow`, `TableCell`, `TableHeaderCell` | data-driven (`columns` + `rows`) and children modes; compact, balanced, spacious density; rows, columns, grid, none dividers; zebra striping; row hover; pixel and proportional column widths with `min_width`; start, center, end alignment; middle, top, bottom vertical alignment; wrap and truncate overflow; default, custom and hidden empty states; sortable headers with single and Shift multi-sort; row selection checkboxes with select-all indeterminate; expandable detail panels; row status indicators; grouped rows with collapsible group headings; column settings (show, hide and reorder columns through `TableColumnSettings`); tree rows (`TableRow::sub_rows`) with sm, md, lg indents, a chosen tree column, an expand-all header toggle and row-click expansion; a "Load more" button for incremental loading, with its busy state; column resizing (`column_widths`, `on_column_resize_end`, `resize_min_width`, `resize_max_width`, `TableColumn::resizable`) by dragging a boundary or with the arrow keys (10px, 50px with Shift), Home and End, a proportional column trading width with the next one, the last column taking the rest and the last proportional column flexing without a handle, the header revealing every boundary on hover; sticky columns (`sticky_start_columns`, `sticky_end_columns`) pinned to the scroll area's edges over an opaque base that replays the row's stripe, selection and hover, with edge shadows that fade in while columns hide behind them (at once under reduced motion); pagination (`TablePagination`, with `paginate` to slice a page's rows) above, below or on both sides, each side named apart, start, center or end aligned, hidden on a single page; filtering (`TableColumn::filter`, `filters`, `on_filter_change`) of text, number, choice and multi-choice columns, behind a funnel that opens the control in a popover with Reset and Apply, or inline under the labels (`TableFilterVariant::Inline`, `InlineCompact`) applying as it changes; long tables that build only the rows in view (`virtual_rows`); full bleed inside a `Card` |
| `TableSelectionToolbar` | a muted sm `Toolbar` for a table's selected rows: the caller's actions in the start (and center) lanes, the translated selected count (or the caller's own label) and an "Unselect All" ghost button that calls `on_clear`; sm, md, lg; section, transparent, muted; dividers; renders nothing with no row selected |

Pointer, keyboard (Tab, Enter, Space), focus and accessibility labels come
from `gpui-base`, GPUI Kit's unstyled layer. Astryx's focus outline is drawn
only for keyboard focus, like `:focus-visible`.

### Selectable text

Text is not selectable by default, unlike on the web. Give it an id to make
it so:

```rust
Heading::new(2, "Release notes").selectable("title");
Text::new("Faster lists, new themes.").selectable("notes");
```

Drag over it, double click a word or triple click a line, then copy with
Ctrl-C or Cmd-C. A drag runs on through every selectable text of the window.
The window needs the root `gpui_astryx::open_window` gives it, and the
highlight is the theme's accent. A drag that selects text in a
`ClickableCard`, a `SelectableCard` or a clickable row does not click it.

## Theming

```rust
use gpui_astryx::{Theme, tokens::{Mode, themes}};

Theme::set_theme(&themes::NEUTRAL, cx); // keeps the mode
Theme::set_mode(Mode::Dark, cx);        // stops following the system
Theme::follow_system(cx);               // follow light/dark again
let t = cx.tokens();                    // typed tokens: t.color.accent, t.space.s4, ...
```

The default follows the system appearance; `gpui_astryx::open_window` keeps
it in sync. Changes also reach GPUI Kit's base theme, so scrollbars and other
foundation pieces match.

`cx.tokens()` is a shared handle (`Rc<Tokens>`): keep it as long as you need,
and pass `&t` where a function takes `&Tokens`.

### Your own theme, in the gallery

`cargo run -- --page themes` opens a page to make one: start from a bundled
theme and change its accent, neutral colors, contrast, corners, text sizes,
fonts and any single token. The whole gallery draws with it at each step, and
the page gives it as JSON or as Rust to copy into an app. The next section
shows both.

To go on with a theme later, save its JSON and open it with
`cargo run -- --page themes --theme-file theme.json`. The page never writes to
the file, and a save made elsewhere replaces what the page shows.

### Your own theme, at runtime

`ThemeBuilder` makes a theme from another while the app runs, with nothing to
install or generate:

```rust
use gpui_astryx::{Theme, tokens::{Color, Token, TokenValue, custom::ThemeBuilder, themes}};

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

### Your own theme, from `defineTheme`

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
for one version of gpui-astryx and says so at compile time if another needs it
generated again.

`cargo run -p gpui-astryx --example custom_theme` shows
[an example](crates/gpui-astryx/examples/custom_theme).

A theme can hold more than GPUI components here draw. The command warns about
each of these and leaves it out: CSS properties and selectors without a Rust
form, variants of the app's own (`variant:primary-muted`), indicators,
component icon slots, component rules in `onDark` and `onLight`, and tokens
Astryx does not have. An icon that is not made of paths, circles and
rectangles in `currentColor` falls back to core's, also with a warning.
`adaptations` (values for a touch screen or a narrow window) are left out too,
without a warning. A generated theme is compiled in; `ThemeBuilder` can start
from it to change it at runtime.

### Component styles and fonts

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
screenshots and runs in CI (see [parity/README.md](parity/README.md)).

Font stacks resolve like a browser: the first installed family in the theme's
CSS stack wins, and CSS generics (`system-ui`, `monospace`, `serif`) expand to
the platform's usual families. On Linux, `monospace` follows fontconfig, as
Chrome does. After adding fonts with
`cx.text_system().add_fonts`, call `Theme::refresh_fonts(cx)`.

## Localization

Built-in text, such as a banner's Expand and Dismiss, a field's Optional
marker, a key's Ctrl and a text area's counter, uses Astryx's message keys
and catalogs, exported from Astryx's `locales` with the tokens: its English,
its 30 translations and its `pseudo` locale. Set the locale with a BCP 47
tag; plural categories and numbers follow it:

```rust
gpui_astryx::i18n::set_locale(cx, "fr-FR");
```

A tag finds its catalog as Astryx's `resolveLocaleChain` does (`fr-CA` falls
back to `fr-FR`, `pt` to `pt-BR`), and a message a catalog leaves out shows
in English. An app can still answer the keys it wants worded its own way;
its translator comes before the bundled catalogs:

```rust
gpui_astryx::i18n::set_translator(cx, |message, _| match message.key {
    "@astryx.banner.expand" => Some(message.format("Déplier")),
    _ => None,
});
```

A message's `args` hold the values its pattern names, `message.locale` the
locale, `message.pattern()` Astryx's ICU MessageFormat pattern for it, and
`message.format` formats a pattern of the app's own with the locale's rules.
`cargo run -- --locale ja-JP` and `cargo xtask shot --locale ja-JP` show the
gallery in a locale.

Dates and times (`Calendar`, `DateInput`, `DateRangeInput`, `DateTimeInput`, `TimeInput`, `Timestamp`) are written with the date, time and zone
patterns Chrome's `Intl` uses for each of Astryx's locales, exported with
the tokens and formatted with ICU4X; relative phrases ("2 hours ago") come
from the same export. `DateInput` reads typed dates with each locale's words and field order,
exported from Astryx's own parser, and `TimeInput` typed times with its separators and words for
morning and afternoon; `DateTimeInput` reads both ways. Components that read the current time (`Calendar`,
`DateInput`, `DateRangeInput`, `DateTimeInput`, `TimeInput`, `Timer`, `Timestamp`) read `gpui_astryx::clock::now`, which an app or test can pin:

```rust
gpui_astryx::clock::set_now(cx, Some(std::time::SystemTime::UNIX_EPOCH));
```

## Layout

| Path | What |
| --- | --- |
| `crates/astryx-tokens` | `no_std`, zero-dependency typed tokens for every theme and mode, usable without GPUI |
| `crates/gpui-astryx` | the theme global and components |
| `crates/gallery` | the showcase app (`cargo run`) |
| `crates/bench` | how long frames take (`cargo xtask bench`) |
| `tools` | the Node tools, one pnpm workspace with one lockfile; the pinned `@astryxdesign/*` versions are its catalog (`pnpm-workspace.yaml`) |
| `tools/token-export` | Node exporter: Astryx core's resolver |
| `crates/parity` | the parity check against Astryx web, and `gallery-shot` (headless gallery screenshots) |
| `parity` | parity cases and `contracts.json`, Astryx's documented props per component |
| `tools/parity-web` | the web side of the parity check: headless Chrome and the DOM walker |
| `xtask` | `cargo xtask tokens` (Rust codegen), `export-tokens` (Node + codegen), `theme` (an app's own theme), `parity`, `shot`, `bench`, `astryx` |

### Updating Astryx

1. Bump the `@astryxdesign/*` versions in the catalog in
   `tools/pnpm-workspace.yaml` and run `pnpm install` in `tools`.
2. Run `cargo xtask export-tokens`, review the diff of
   `crates/astryx-tokens/data/tokens.json` and `parity/contracts.json`, and
   commit them with the generated Rust.
3. Run `cargo test --workspace` (the contract test lists option values
   Astryx added) and `cargo xtask parity all`.

CI fails when the committed tokens, contracts or generated Rust drift from
the pinned packages.

## Known gaps

- `AspectRatio`'s `ellipse` shape is not ported: GPUI clips to rectangles
  only, so it cannot clip content to an ellipse. Its `cover` and `contain`
  stretch children that have no size of their own, where Astryx sets every
  child to the box's size; an image needs its own object fit.

- A box given both a width and a smaller max width (a `Center` or `Stack`)
  lays out at the max width, but a container sized by its content still
  makes room for the full width; Chrome sizes the container to the clamped
  width.

- `EmptyState` breaks its title and description into lines at its text
  group's 360px and centers each line as its own box, because GPUI centers a
  wrapped line with the space it broke at, half a space left of Chrome. In a
  container narrower than that, GPUI wraps those lines again and the
  correction is lost.

- `Calendar` shows the Gregorian calendar only: Astryx's `calendar` prop
  (Buddhist, Hebrew, Islamic and others) is not ported. It is always
  controlled, like the other inputs here, so Astryx's `defaultValue` has no
  counterpart: a date picked shows once the app passes it back. Four Persian
  month names lack the hamza Chrome writes, as ICU4X's data omits it. GPUI
  has no `aria-current` or `aria-multiselectable`, so today and a range
  calendar are not announced as such. A disabled day takes no focus from a
  click, where Astryx's does, and the disabled previous and next buttons
  keep their tab stops as Astryx's do but are not announced as disabled. A
  theme's hover rules for the `calendar-nav` target are not read. A calendar
  too narrow for its title on one line wraps it with each line about 2px
  left of Chrome's, for the reason given for `EmptyState`.

- `DateInput` is Astryx's mouse and keyboard field only: the bottom sheet
  with month and year wheels and the browser's own date field, which Astryx
  shows on touch screens, are not ported, nor are calendars other than the
  Gregorian. Astryx hands text its own rules cannot read to the browser's
  `Date` as a last resort; here that text is an invalid date. The rules
  themselves are tested against Astryx's parser in all of its locales. It
  posts no form value (`htmlName`), takes no `changeAction`, and does not
  hand its description, status message or disabled message to screen
  readers, for the reason given for `TextInput`; nor is its text announced
  as opening a dialog. Tab into the text does not select it, as a browser
  does. Without a width the field is as wide as its container gives it,
  at least 180px, where Chrome makes room for 20 characters.

- `DateRangeInput` has the calendar popover only: the bottom sheet of
  scrolling months, which Astryx shows on touch screens, is not ported, nor
  are calendars other than the Gregorian. A preset holds its range, where
  Astryx's works one out on each render (`getRange`): build the presets as
  you render for one that follows today's date. It takes no `changeAction`.
  Screen readers are not told that a preset is disabled, as gpui-base's
  button says so only of one that takes no focus, nor which is applied, or
  that the field is busy, invalid or opens a dialog: GPUI has no
  `aria-current`, `aria-busy`, `aria-invalid` or `aria-haspopup`.

- `TimeInput` is Astryx's typed field only: the bottom sheet with time
  wheels and the browser's own time field, which Astryx shows on touch
  screens or for some `presentation`s, are not ported. Its rules for typed
  times are tested against Astryx's parser in all of its locales. It takes
  no `changeAction` and whole minutes for `increment`. As with `DateInput`,
  its description, status message, disabled message and busy state are not
  handed to screen readers, Tab into the text does not select it, and
  without a width the field is as wide as its container gives it, at least
  120px, where Chrome makes room for 20 characters.

- `DateTimeInput` is Astryx's mouse and keyboard field only: the bottom
  sheet and the browser's own date and time fields (`presentation`,
  `nativePicker`) are not ported, nor are calendars other than the
  Gregorian. It takes no `changeAction` and whole minutes for
  `timeIncrement` and `timeOptionInterval`. What `DateInput` and
  `TimeInput` do not hand to screen readers, it does not either. The
  highlighted preset time is announced as a key moves to it rather than
  given as the text's `aria-activedescendant`, which GPUI takes only from
  an element inside the focused one, and the list is in a layer of its own.

- An element in a `Blockquote`'s cite whose line is taller than the cite's
  supporting text, such as a `Link` (which draws body text), can make the
  cite a pixel shorter than on Astryx web in some themes. Chrome aligns the
  element's baseline with the cite's own line and grows the line to fit
  both; GPUI's layout has no text baselines, so the cite is as tall as the
  element.

- GPUI's Linux text system (cosmic-text) picks the installed face nearest
  the requested weight and never sets a variable font's weight axis, so
  stacks prefer families that ship static faces. With only a variable family
  installed, every weight draws as the face's default, usually regular.
- GPUI has no group opacity: it fades each primitive on its own, where
  Astryx fades a disabled control as one group. Components paint what the
  faded group shows instead (a thumb, checkmark, dot or label over its fill
  is painted opaque, mixed with the color behind the control), which is
  exact when that color is the page or an enclosing Card's background. Over
  anything else, such as an image or a translucent panel, the tone is off.
  Elements a component cannot recolor still fade on their own: a disabled
  Button's extra children, a disabled SegmentedControl's icons and a
  disabled List row's end content (a Badge's label there shows less
  contrast than on Astryx web).
- GPUI cannot transform an element, so a pressed `Button` does not shrink
  to 98% as on Astryx web; it looks as Astryx's does under reduced motion
  (the pressed overlay alone). Its parity cases press it with reduced motion.
- Text is selectable only where `Text::selectable` or `Heading::selectable`
  asks for it, and not when `max_lines` cuts it. The words components draw
  themselves (a label, a table's text cells) are not. Copying trims the
  spaces around the selection, as GPUI Kit's own shortcut does.
- A `Text` or `Heading` cut by `max_lines` shows no tooltip with its full
  text, where Astryx's `hasTruncateTooltip` (on by default) adds one.
- `Button`'s `click_action` takes a GPUI `Task` where Astryx's
  `clickAction` takes a promise. Parity covers `isInterruptible` at rest
  only: its web side turns animations off, which leaves Astryx's delayed
  content hide unapplied, so the held-back spinner of an action's or an
  interruptible button's loading is checked by headless tests instead. It
  has no form props (`type`, `name`, `value`, `form`) and no tooltip
  showing a cut label on keyboard focus. With an `href` it opens the link
  with the platform, so `target`, `rel` and `as` are not ported.
- A disabled `SegmentedControl` leaves the tab order, where Astryx web keeps
  its selected segment focusable with `aria-disabled`: GPUI Kit's radio
  takes a disabled radio out of the tab order itself. Its disabled message
  therefore shows on hover only. The selection slides for pointer and
  keyboard changes; touch drags and their spring are not ported.
- A disabled `Switch` leaves the tab order, where Astryx web keeps it
  focusable with `aria-disabled`: GPUI Kit's switch takes a disabled switch
  out of the tab order itself. Its disabled message therefore shows on hover
  only. The message centers on the switch's row, where Astryx anchors it on
  the switch (`Tooltip` has no separate anchor). A loading switch is not
  announced ("Loading": GPUI has no live region), `changeAction` and its
  optimistic value and `htmlName` are not ported, and `label_icon` takes an
  element rather than a semantic icon name. The thumb moves at once instead
  of sliding, and the touch presentation (a thumb that lifts and follows the
  finger) is not ported.
- A disabled `RadioList`'s options leave the tab order, where Astryx keeps
  them focusable while the group has a disabled message: GPUI Kit's radios
  take disabled options out. The message therefore shows on hover only.
  `htmlName` and the container and control style props are not ported.
- A disabled `Checkbox` leaves the tab order, as a disabled `Switch` does
  (GPUI Kit's checkbox takes it out), so its disabled message shows on hover
  only and centers on the box and label, where Astryx anchors it on the box.
  A read-only checkbox is not announced as read-only, and a loading one is
  not announced as busy (GPUI has no live region). `changeAction` and its
  optimistic value and `htmlName` are not ported, `label_icon` takes an
  element rather than a semantic icon name, and the touch hit area around
  the box is not ported.
- `Kbd` reaches screen readers ("Command + K", spelled out as on Astryx
  web) only when given an `id`: GPUI leaves elements without one out of its
  accessibility tree, and two identical shortcuts side by side would share a
  derived one, which GPUI rejects. A key whose glyph the body font lacks (⌫ ⇥ ↵)
  falls back to another font as in Chrome, but parity only moves GPUI's
  baseline onto Chrome's for a case drawn with one font, so each parity case
  holds keys of one font. The arrow keys have no parity case:
  Chrome spreads an arrow's one-pixel shaft over two device rows and GPUI
  snaps it to one, which moves the measured ink bounds by up to 5px.
- `TabList` paints its scrolled edges' fades over the tabs in what lies
  behind the list, since GPUI has no masks: over a backdrop that is not one
  flat color (an image, a gradient) the fade shows as a band of the
  nearest flat color. Link tabs (`href`) and the navigation pattern
  (`role="navigation"`) are not ported: gpui-base's `Tab` sets its
  accessibility role itself, after the caller's, so a tab cannot become a
  link. The panel link (`panelId`) is not ported either. A tab is disabled with
  `Tab::disabled`, which Astryx web has only as `aria-disabled`.
- `Banner`'s edge compensation pulls in a ghost `Button` passed as
  `end_content` directly, not one wrapped in another element.
- GPUI does not apply a font's kerning between a space and the letter after
  it (Liberation Sans Bold kerns "A" and a space by -0.5px), so text after
  such a pair sits up to a pixel right of Chrome's; parity cases avoid those
  pairs. The trailing-space wrap described under `TextArea` below affects
  every wrapping text, `Banner`'s included.
- `Popover`, `DropdownMenu`, `Selector` and `MultiSelector` place their layer as Astryx's
  layer runtime does: flipped, then slid along the trigger, when it does not
  fit, kept `--spacing-4` from the window edges and capped to the window.
  GPUI reports a layer's size only once it is painted, so a layer that must
  move lands in its place one frame after it opens, while it is still
  fading in. `Popover` fades and slides in as Astryx's does, but does not
  grow from 95% (GPUI cannot scale an element). There is no bottom-sheet
  presentation and no separate anchor (`anchorRef`). GPUI Kit's popover
  gives its content the dialog role itself and takes no label for it, so
  `label` and `role` are not ported, and GPUI's accessibility tree has no
  modal marker (`isModal`). Escape always
  closes it (`hasEscapeDismiss`), opening always moves focus into it
  (`hasAutoFocus`), and `isEnabled` is not ported.
- `DropdownMenu` fades and slides in as `Popover` does. There is no
  bottom-sheet presentation (`presentation`) and no `items` data array
  (rows are passed as children). A sub-menu's `Adaptive` presentation
  flies out, as Astryx's does on a pointer device; GPUI has no touch-only
  mode to drill in from. Disabled rows stay reachable by arrow keys and
  typeahead, as Astryx's do. The trigger opens the menu on a click, not
  on the press as Astryx's does, so there is no press, drag and release
  onto a row.
- `MoreMenu` takes `DropdownMenu` rows rather than Astryx's `items` data
  array, and has no `presentation` (see `DropdownMenu`). Its focus
  parity case presses Escape to close the tooltip, as `IconButton`'s does:
  the tooltip's box is centered on a text width GPUI rounds up to a whole
  pixel, which moves its glyphs by up to a pixel.
- `ContextMenu` has no bottom-sheet presentation and no long press, as
  GPUI reports no touch input (`presentation` is not ported), and
  `triggerAs` is not ported (GPUI has no inline elements). A disabled
  context menu passes the right-click to what is under it, where a
  browser shows its own menu. The menu opens as the right button goes
  down, as Chrome's `contextmenu` event does on Linux and macOS (Windows
  fires it on release). Its rows are passed as entries rather than
  Astryx's `items` data objects.
- `Overlay` cannot read its media's corner radius as Astryx's does; set
  it with `radius`. Its scrim does not fade in when it first shows
  (Astryx's `@starting-style`), and does not take the pointer from the
  media under it. There is no tap to toggle on touch screens. The parity
  cases show the hover reveal only as hidden: parity's headless Chrome
  reports a pointer that cannot hover, where Astryx's hover mode becomes
  tap to toggle.
- `MediaTheme`'s `auto` mode takes its `fallback` side: Astryx measures
  the surface painted behind it, which GPUI cannot read. `fallback` has
  no parity case for that reason.
- `FormLayout`'s horizontal-labels layout gives only fields (text
  inputs, text areas, number inputs, selectors, sliders and radio lists)
  their two cells; anything else takes a whole row, where Astryx's grid
  puts it in the next cell. GPUI's grid has only equal columns, so the
  label column is as wide as the widest label measured on the frame
  before: the first frame lays each label out at its own width. Labels
  in it do not wrap. Its `defaultEntryErrorBehavior` is read
  by `DateInput`, `TimeInput` and `DateTimeInput`; a `NumberInput` shows its entry error at Enter or blur
  under both values. A form's default optionality sets only which marker a label
  shows: GPUI has no `aria-required`.
- `InputGroup` takes `TextInput`, `NumberInput`, `DateInput`, `TimeInput`, `Button` and
  `InputGroupText` members; `Selector`, `MultiSelector` and the inputs not ported yet
  (typeahead, tokenizer) do not join it, nor do `DateRangeInput` and
  `DateTimeInput`, as on Astryx web. A focused member is
  not raised over the member after it, which draws its start border over
  the focused input's end border, or over the end of a focused button's
  ring: GPUI paints siblings in order and has no z-index in flow.
- `ScrollableArea` draws no scrollbar: Astryx shows the platform's native
  one (and parity hides Chrome's), and GPUI's overflow draws none. Its
  `overscroll` setting is not ported, nor `stickyContainment`, which
  only matters to a Sticky (not ported either). Its logical axes and
  padding map to left-to-right only.
- GPUI scrolls every container under the pointer and jumps three lines
  per mouse-wheel step. `ScrollableArea`, `Stack`, `Layout`, `SideNav`,
  `TabList` and `Table` scroll as a browser does instead: only the
  innermost container that still moves, a wheel step gliding over 150 ms
  (at once under reduced motion), a touchpad following as it is. Apps get
  the same for their own containers with `ContainScroll::contain_scroll`;
  something that takes the wheel for a container (a cover over live
  content) shares its `ScrollGlide` (`contain_scroll_with`,
  `ScrollGlide::scroll`).
- `MetadataList` sizes its label column from the labels and icons
  measured on the frame before, like `FormLayout`: the first frame lays
  each label out at its own width. GPUI has no baseline alignment, so a
  label and its value are lined up from the font's metrics, as Chrome's
  grid places them. The Show more toggle draws Astryx's focus ring where
  Chrome draws its default focus outline with the same values.
- `Timer` writes its compact units as `Intl` does for Astryx's locales
  (narrow unit style and list joining, from Node's ICU) and as English for
  any other; `pseudo` is English. Its `<time>` element's ISO 8601
  `dateTime` has no GPUI counterpart. Parity pins Chrome's clock for its
  cases (`PARITY_NOW` in the web harness), and its code-type case shows no
  colon: Chrome draws a theme's bundled JetBrains Mono, which leaves a
  colon between digits on the baseline, where GPUI draws the installed
  JetBrains Mono, which raises it.
- `Timestamp` formats the Gregorian calendar only, as Astryx's locales
  all use it. Long zone names ("Eastern Daylight Time", used in its
  accessible name and full card line) differ from Chrome's for `ko-KR`,
  `no-NO`, `uk-UA` and `vi-VN`, where ICU4X's data and Chrome's ICU
  disagree; short names and offsets match. Copying is synchronous in GPUI
  and cannot fail, so the "Copy failed" message never shows. Without a
  link or card it is plain text with no tab stop, where Chrome's `<time>`
  takes none either; with a card but no link it is a tab stop drawing
  Astryx's focus ring rather than Chrome's default outline. GPUI underlines
  through descenders, where Chrome's `text-decoration-skip-ink` leaves a
  gap around them, so its link case reads a phrase without descenders.
  Its code-type case shows no colon (see `Timer`), and its card case puts
  the copy button on the row with the widest label, since the comparator
  credits GPUI's text rounding per row, not per grid column.
- `Selector`'s popup defaults to below the trigger rather than overlaying
  the selected option over it, and has no bottom-sheet presentation
  (`presentation`). `changeAction`, `renderOption`,
  `renderValue`, `htmlName`, and `InputGroup` integration are not
  ported, and `start_icon` and an
  option's `icon` take an element rather than a semantic icon name. An
  element can be drawn once, so while the list is open the selected
  option's icon shows in its row and not in the trigger, where Astryx
  shows it in both.
- `MultiSelector` has no bottom-sheet presentation (`presentation`), no
  trigger of your own (`renderTrigger`, `handleRef`) and no row actions
  (an option's `action`, which turns the list into a grid). `changeAction`,
  `renderOption`, `htmlName` and `InputGroup` integration are not ported.
  Astryx announces the selection and the number of search results through a
  live region, which GPUI does not have. With `has_search`, Astryx's popup
  is never narrower than the browser's default text input; here it follows
  the trigger's width, so parity cases with a search use a trigger wide
  enough for both. The same goes for `Selector`.
- `Dialog` slides in from the control that opened it, as Astryx's does,
  but does not grow from 95% (GPUI cannot scale an element). GPUI reports
  no element's bounds, so the opener's place is known when it is a
  focused `Button`, which records its own; another opener counts as the
  pointer's position, or, opened from the keyboard, the dialog rises from
  below as Astryx's does without a trigger. Its `padding` and
  `position` offsets are in pixels, where Astryx also takes a spacing step
  or any CSS length. The dialog does not see the title of a
  `DialogHeader` it holds inside a `Layout` (Astryx links them through
  `aria-labelledby`, and GPUI has no relations), so `aria_label` names it.
- `AlertDialog` has no touch presentation (Astryx's under a coarse
  pointer: iOS's 320px phone width, the alert scaling in and fading out,
  a press sliding across the actions), as GPUI reports no pointer type.
  Its `width` is in pixels, where Astryx also takes a CSS length, and its
  inline preview is not announced as a group.
- `CommandPalette` does not announce the highlighted command to screen
  readers: Astryx points the search field at it (`aria-activedescendant`),
  and GPUI allows that only for an element inside the focused one. When a
  search finds nothing it announces "No results", also when
  `empty_search_text` shows something else. An item has no `aria-disabled`,
  which GPUI lacks, and a `CommandPaletteItem` with content of its own needs
  an `aria_label`. A message that wraps sits half a space left of Astryx's
  on each wrapped line, as GPUI centers a line with the space it broke at. A
  search's task has no error to report, so one that fails answers with an
  empty list. Its `width` and `max_height` are in pixels, where Astryx also
  takes a CSS length. A `CommandPaletteInput` outside a palette fills the
  width it is given, and has none of its own, where a browser gives a text
  field one.
- `Drawer` is not a native `<dialog>`: without a scrim it is a panel drawn
  over the page that leaves the page usable, and Escape closes it while
  focus is on the page unless another modal layer holds focus, where
  Astryx keeps one stack of open layers so only the topmost closes. A
  narrow window is one 640 pixels wide or less, as Astryx's mobile
  breakpoint, but the drawer keeps no room for a device's safe area at
  its bottom edge. Its `width` and `padding` are in pixels, where Astryx
  also takes a CSS length and a spacing step. A drawer holding a
  `DrawerHeader` inside a `Layout` is named by its `label`, as Astryx's.
- `Layout`'s regions take a `role` and `label` for screen readers, and a
  scrolling content or panel whose content overflows becomes a named group
  as in Astryx; GPUI exposes no node for a label without a role, so a label
  alone names only such a scroll region. Parity cannot see the accessibility
  tree, so a unit test covers the role a region takes. Its `padding` and the
  regions' are in pixels, where Astryx takes a step of the spacing scale.
- `Resizable` sizes are in pixels: percent and string sizes, a container
  to measure them against (`containerRef`), saved sizes (`autoSaveId`),
  groups of regions sharing a container (`regions`, `shrinkOrder`) and
  the legacy width options are not ported. A collapsing or opening panel
  changes size at once, without Astryx's slide or its velocity-driven
  release, and the handle does not follow a right-to-left layout. The
  handle does not build on gpui-base's `resize_handle`, whose grab band is
  a fixed 9px: Astryx's is `--spacing-4` wide, capped by the pane, and its
  pill grabs too.
- `Tooltip` fades and slides in as Astryx's does, but does not grow from 95%
  (GPUI cannot scale an element). It does not describe its trigger to screen
  readers (`aria-describedby`): GPUI's accessibility tree has no relations
  between nodes, and the trigger is the app's element, whose node a wrapper
  cannot add a description to. Components with a tooltip, a description or a
  status message of their own (`Button`, `Link`, `Avatar`, `Switch`,
  `Selector`, `Slider` and the like) hand that text to screen readers as the
  control's description instead. Like Astryx's, it opens on keyboard
  (focus-visible) focus, not on focus from a click. Of `focusTrigger`'s
  choices, `auto` (the default) acts as `always`, opening for focus anywhere
  inside the trigger: Astryx leaves out focus inside a trigger that is not
  focusable itself, but the trigger is the app's element, whose focus handle
  a wrapper cannot read, so focus on it and focus inside it look the same.
  It has no touch behavior (`touchTrigger`) or separate anchor
  (`anchorRef`). A text trigger's dashed underline follows Chrome's dash
  pattern and antialiasing on Linux. In gothic, matcha and y2k, the text of
  a tooltip can sit a pixel right of Chrome's for some strings: GPUI rounds
  each text element's width up to a whole pixel, which moves centered text
  by up to half of one, and the glyphs snap to the next device pixel.
  Whether it fits on a side leaves out its gap to the trigger
  (`--spacing-1`), which gpui-base does not count: with room for the
  tooltip but not the gap, it stays closer to the trigger where Astryx's
  flips.
- `HoverCard` is built on `Tooltip` and shares its gaps, except that, as
  in Astryx, any focus opens it, a click's included. Its accessible name
  (`label`) is not ported: GPUI's accessibility tree cannot name the
  card's popup apart from its trigger.
- `Outline` has no DOM to find headings by id: each item names its
  heading's child index in the scroll container (`OutlineItem::target`),
  whose `ScrollHandle` the app passes; there is no nearest scrollable
  ancestor to find. A link lands on its heading at once, as Astryx does
  under reduced motion, so its navigate end follows its start in the same
  frame. Astryx's `href` hash and its `linkComponent` have no GPUI
  counterpart. Each link is one line, so the active bar is placed from its
  index rather than anchored to the link (CSS anchor positioning).
- `InfoTip`'s tooltip has the gaps given under `Tooltip`. A field's
  `label_tooltip` puts one after the label of `TextInput`, `TextArea`,
  `NumberInput`, `DateInput`, `TimeInput`, `DateTimeInput`, `Selector`, `MultiSelector`, `Slider`, `RadioList` and
  `Switch`; beside a hidden label it sits before the control and shows only while it has keyboard
  focus, as Astryx's does. Parity
  shows a label tooltip open beside a hidden label only: beside a visible
  label, the button's focus ring touches the label's last glyph, so ring
  pixels read as the label's ink. The button follows the label, at a
  fractional pixel in Chrome, so its icon antialiases differently there
  (`NumberInput`'s case declares it).
- `List` has no layout animation (`animatedLayout`), swipe actions
  (`swipe`) or nested-control ownership (`interactiveRef`), and link rows
  open with the platform, so `target` and `rel` are not ported. Its
  `virtual_items`, which Astryx's `List` has no equivalent of, give every row
  the first one's height, and build every row in a reorderable list.
  Reordering
  has no touch press-and-hold, no spring glide of the rows into place, no
  scrolling while a drag nears the window's edge and no screen reader
  announcement of each move. A disabled button or link row leaves the
  tab order, where Astryx web keeps it reachable with `aria-disabled`:
  GPUI Kit's button takes a disabled button out of the tab order itself. A text
  header names the list for screen readers; GPUI has no relations, so it is
  copied as the list's label rather than referenced (`aria-labelledby`), and
  a header built from other elements names nothing.
  A cut label keeps the spaces and punctuation before its ellipsis, as
  Chrome does; GPUI's own truncation drops them, so List and
  SegmentedControl draw their own.
- `TreeList` has no layout animation (`animatedLayout`), and its links open
  with the platform, so `target` is not ported. A label is text, not an
  element. Enter and Space on a row run its own link or click handler;
  Astryx also presses the first button in a row that has neither, where here
  Tab reaches that button. A disabled row's start and end content fade layer
  by layer, as GPUI has no group opacity: white text on a solid `Badge`
  there reads fainter than Astryx's. GPUI has no `aria-disabled`, so a
  disabled row is not announced as such, and rows are siblings in the
  accessibility tree, placed by their level and position rather than nested
  in groups.
- `ProgressBar` marks keep Astryx's default 2 by 8 pixel tick: no bundled
  theme sizes the `progress-bar-mark` target, so none is exported to read.
  The tooltip a focused mark shows has no parity case of its own; it is
  the ported `Tooltip`, which has its own.
- Built-in text follows the locale's language but not its direction: an
  Arabic or Hebrew locale does not turn the layout right to left. Only
  Dialog, Popover, Tooltip and Slider follow gpui-base's
  `LayoutDirection`; the rest lay out left to right. Ordinal
  plural categories are English's in every locale (no ported message uses
  them), and plural and number rules cover Astryx's locales only; any other
  language counts as English does.
- `TextInput`, `TextArea` and `NumberInput` do not hand their description,
  status message or disabled message to screen readers: GPUI Kit's editor
  builds its own accessibility node and takes no description for it.
- `TextInput` does not join an `InputGroup`. The `loading` spinner of
  `TextInput` and `TextArea` shows for the caller's flag only: Astryx
  also shows it while a `changeAction` is under way, which takes a GPUI
  task here no more than `onChange` does. Parity covers the
  disabled message and the tooltip status variant at rest; their tooltips
  are covered by headless tests. `TextInput` passes `enterKeyHint`,
  `autoCapitalize` and `hasAutoCorrect` to a touch keyboard, but GPUI
  asks for no keyboard layout (`inputMode`), knows no autofill
  (`autoComplete`), and ties spellcheck to autocorrect (`hasSpellCheck`).
  Unset, GPUI Kit turns capitalization and autocorrect off, where a browser
  keeps its own defaults.
- `FieldStatus` does not announce its message (GPUI has no live region)
  and has no `id` for a control's `aria-describedby`; it appears at once,
  without Astryx's slide-down entry. Alone, an attached status paints over
  the control above it as on the web, where a field keeps its control on
  top; the docs show the reversed column that does the same. A word that
  ends a line exactly wraps as described under `TextArea`, so its parity
  messages avoid that edge.
- `Breadcrumbs` takes text separators only, and opens an item's URL with
  the platform (no `as`). GPUI has no `aria-current`, so the current page
  is not announced as such; it is drawn as Astryx draws it. An item's
  `menu` takes `DropdownMenu` rows rather than Astryx's data objects. Its focus parity cases show a
  lone item: the ring, 5px out, crosses a neighboring separator 4px away,
  which the comparator reads as that separator's ink.
- `Stepper` takes each `Step`'s index from its position (no `step`
  prop). GPUI has no `aria-current` or `aria-disabled`: the current step
  is not announced as such, and a disabled step's button keeps its tab
  stop but does nothing, as Astryx's `aria-disabled` button does, without
  saying it is disabled. The track's fill and the summary's previous and
  next buttons do not follow a right-to-left layout.
- `Citation` opens its URL with the platform, so `target` and `rel` are
  not ported, and it shows no native `title` tooltip on hover. Astryx gives
  a linked citation no focus style, which leaves Chrome's default outline;
  this one draws the theme's focus ring, and parity has no focus case. Its
  `src` image is drawn with GPUI's image element and, as with `Avatar`,
  parity does not compare image pixels; its icon cases use an element.
- `CodeBlock` colors JSON and Rust only; code in another language is drawn
  in one color. Diffs (`isDiff`), collapsing, custom tokenizers and
  per-block syntax themes are not ported, and a theme's own rules for the
  header, title or copy button (no bundled theme has any) are not read. A Rust raw string opened with more
  than four `#` is not read as one string. A copy cannot fail in GPUI, so
  there is no `onCopyError`. All of the code is laid out at once, so a very
  long file costs more than its visible part. Wrapped code breaks as
  described under `TextArea`, and its parity cases avoid that edge. GPUI
  rounds a line's height to a whole pixel, so several lines of `sm` code can
  stand slightly apart from Chrome's; the `sm` parity cases have one line.
  The focus ring follows the block's rounded corners, where Chrome cuts a
  square ring along them.
- `TextArea` has the same gaps as `TextInput`. Its resize grip has no
  keyboard or accessibility counterpart (neither has Chrome's), and the
  height it sets is kept per field for as long as the field is shown, not
  reported. A word that fills a line exactly,
  followed by a space, wraps to the next line in GPUI, where CSS lets the
  space hang past the edge. `on_paste` reports the pasted text but cannot
  stop the paste. `htmlMaxLength` is not ported: GPUI Kit's multi-line
  state has no length cap or edit validator, and refusing an edit after the
  fact would move the caret.
- `NumberInput` has the same `InputGroup` gap as `TextInput`. It posts no
  form value (`htmlName`, `autoComplete`), takes no `onKeyDown`, and shows its steppers on every pointer, where Astryx
  hides them for coarse (touch) pointers. Parity covers it at rest, hovered,
  focused and with a stepper hovered or pressed; typed drafts, rejections,
  stepping and held steppers are covered by headless tests.
- `Pagination` is controlled with no optimistic page: `on_change` reports
  the page asked for, and the caller passes it back. `changeAction` and
  page links (`getPageHref`, `as`) are not ported, and page changes are
  not announced (GPUI has no live region). Disabled controls leave the Tab
  order, as `Button` does, where Astryx keeps them focusable; that goes for
  disabled dots too. The chevrons do not mirror in right-to-left layouts,
  and a dot changes color at once, without Astryx's fade. Parity covers the
  variants at rest and a page button hovered and pressed; clicks, steps,
  the dots' arrow keys, the page box and the page-size selector are covered
  by headless tests.
- `Section` takes pixel sizes (GPUI lengths through `Styled`) where
  Astryx also takes CSS strings, and has no `as` or `xstyle`.
- `ButtonGroup` moves focus with GPUI Kit's `Toolbar`, with `AvatarGroup`'s
  gaps: each button is its own Tab stop where Astryx's group is one Tab stop
  with roving focus, Home and End do not jump to the ends, and the group
  announces itself as a toolbar rather than a group. A disabled group's
  buttons leave the tab order, as a disabled `Button` does, where Astryx
  keeps the group's one stop. The touch presentation (a press that slides
  across the buttons, grown touch targets) is not ported, and the members
  do not follow a right-to-left layout. Its parity cases with solid
  members declare a `fuzzy` allowance: in matcha, chocolate and stone,
  Chrome and GPUI antialias the curves of several rounded solid buttons,
  and the white divider along them, differently enough that together they
  exceed the screenshot budget.
- `ToggleButton` reports its next state without the click event, so a
  handler cannot cancel `pressed_change_action` with `preventDefault`, and
  it has no `onClick` of its own or visible `children` in place of its
  label. Its `loading` is `Button`'s; parity leaves it out for the reason
  given under `Button` (a toggle is always interruptible), and the
  optimistic state while an action runs is covered by a headless test.
  `ToggleButtonGroup` has no touch presentation (a press sliding across
  the toggles), and its scope reaches every toggle rendered inside it,
  where Astryx's context stops at a layer (a toggle in a popover a member
  opens).
- `Card` clips what overflows it inside its border, as Astryx's does, but
  with GPUI's rectangular clip, so content reaching into a rounded corner
  is not cut along the curve. A card with a fixed height clips its
  content where Astryx's scrolls (`overflow: auto`).
- `ClickableCard` tells a click on a control inside it from one on its
  surface by whether a focusable element took the press first (GPUI's
  `prevent_default` on mouse down), where Astryx looks for an interactive
  ancestor of the click target: a control that is not focusable passes its
  click on to the card. Its hover and press tints change at once, with no
  `--duration-fast` fade, and it has no touch press (Astryx's press
  controller). It has no `target`, and Ctrl or Cmd-click is an ordinary
  click: GPUI opens every link in the system browser.
- `SelectableCard` tells a nested control's click from the surface's as
  `ClickableCard` does, and like it has no tint fade and no touch press.
- `SelectableCardGroup` takes no part in form submission (`htmlName`).
- `CheckboxList` has no `changeAction` (Astryx's optimistic async change
  with a spinner on the toggled item; set an item's `loading` instead) and
  takes no part in form submission, so `required` only marks the label.
  Items take a plain-text label.
- `Token` has no tint fade and no touch press, as `ClickableCard`. It
  takes no names from PowerSearch (Astryx's `TokenNamingContext`), and
  a link token with a remove button has no Cmd/Ctrl-click to open in a new
  tab.
- `Toast` has no swipe to dismiss (Astryx's pointer and touch drag), and
  its viewport draws above everything, dialogs included, rather than moving
  into the topmost modal outlet. A `Toast` drawn on its own sits at rest:
  only toasts shown through `show_toast` in a `ToastViewport` fade and
  slide in and out, where Astryx animates any card's first render. New
  toasts are not read out (GPUI has no live region; the cards carry the
  alert and status roles), and `isExiting` is the viewport's to set. As in
  `TextArea`, a word that fills a line exactly, followed by a space, wraps
  to the next line.
- `Toolbar` moves focus with GPUI Kit's `Toolbar`, with `AvatarGroup`'s
  gaps: each control is its own Tab stop where Astryx's toolbar is one Tab
  stop with roving focus, and Home and End do not jump to the ends. It
  shows no "← → to navigate" hint (the hint is placed from the focused
  item, which a toolbar of arbitrary controls cannot measure), does not
  watch its lanes wrap to move a bottom divider onto a tab list's
  indicator, and does not fold an `OverflowList`, which is not ported.
- `Avatar` draws `src` and `fallback_src` with GPUI's image element, falling
  back to the initials or icon while an image loads or when it fails; parity
  does not compare image pixels, so its cases cover initials, the icon, the
  status dot and shapes. A link avatar opens with the platform, so `as`,
  `target` and `rel` are not ported. Parity gives the
  status dot's icon a `Spinner`: a text glyph there sits up to 1.5px above
  Chrome's in the themes on Liberation Sans, from the same font metric
  rounding as other text.
- `Thumbnail` draws its image with GPUI's image element, as `Avatar`; parity
  does not compare image pixels, so its cases cover an image that fails to
  load (the placeholder) and the parts drawn over one. It does not announce
  its loading state (Astryx's busy announcement). Under a coarse pointer
  Astryx keeps the remove button shown, widens its hit area by 2px and
  drops the press tint; GPUI reports no pointer type, so none of this is
  ported. Its disabled buttons keep their tab stops without being marked
  disabled for assistive technology, as `ClickableCard`.
- `CommentPin` keeps a disabled pin's tab stop as Astryx does, so it does
  not mark the pin disabled for assistive technology (GPUI Kit's `Button`
  drops the tab stop of a button it marks disabled), as `ClickableCard`.
  A `CommentUser`'s `kind` and `href` only matter to Astryx's Comments
  family, which is not ported.
- `Grid` lays its tracks out with GPUI's grid, which has no `auto-fill`,
  `auto-fit`, `grid-auto-rows` or `justify-items`: responsive columns are
  counted in the width the grid was laid out at the frame before (or the
  width its style fixes), so a grid without a fixed width draws its first
  frame at its cap (or one column), a row height sizes as many explicit
  rows as its items take, and justified items sit in a flex cell. It takes
  an id for that width.
- `AvatarGroup` moves focus between clickable faces with GPUI Kit's
  `Toolbar`: the arrow keys wrap through them as in Astryx, but each
  clickable face (and a clickable overflow) is its own Tab stop where
  Astryx's group is one Tab stop with roving focus, Home and End do not
  jump to the ends, and such a group announces itself as a toolbar rather
  than a group. Astryx's keyboard hint is the toolbar's accessible
  description.
- `Table` implements data-driven and children modes, sorting (single and
  multi-sort), selection, row expansion, row status, grouped rows, column
  settings, tree rows, incremental loading, column resizing, sticky columns, pagination and filtering directly as builder options
  rather than Astryx's React hook plugin registry. Tree rows nest as `TableRow::sub_rows`
  rather than a `childrenKey` field; `sortSiblings` has no counterpart,
  as the caller orders each row's sub-rows, and the expanders carry no
  `aria-controls`. Grouping reads each row's `TableRow::group` rather than
  a `groupBy` function over raw data. Column settings is, as in Astryx, the
  state only (`TableColumnSettings`); no column picker UI comes with it.
  Reordering columns remaps cells by position, so it skips rows whose cells
  span columns. Incremental loading (`useTableInfiniteScroll`) is its
  "Load more" command only: `on_load_more`, `has_more` and
  `loading_more` are the caller's, with no request latch, no automatic
  load when the rows' end scrolls into view, and no focus hand-off when the
  last batch removes a focused button. The button centers under the rows
  but does not stay in view while the table scrolls sideways (Astryx makes
  it sticky). Column resizing reads left to right only; the boundary
  hints do not hide while the table scrolls sideways (Astryx's scroll
  gate) and still take coarse pointers; and a focused separator shows its
  accent line without the browser's own focus outline, which Astryx leaves
  unstyled. A separator announces the width its column had in the last
  frame. A resize keeps the width of every column it does not move (a
  `resizable: false` column, the selection, expansion and status
  columns) out of the remainder the last resizable column absorbs.
  Astryx's `computeColumnWidths` sums only the resizable columns, so a
  press on a handle collapses a proportional `resizable: false` column
  (its text then wraps a letter per line and the rows grow) and pushes a
  pixel one past the table's edge. Headless tests check both; parity
  cannot, as Astryx web fails them. Sticky columns pin in data-driven mode
  only, left to right; the
  pinned base is always the card background (no `--table-sticky-background`
  override), and a pinned cell draws the row's divider at the table's
  border width, with no carried app border (Astryx's
  `--_table-row-divider-app-*`). Parity covers pinned tables at rest: the
  harness does not scroll, so the scrolled state is checked by a headless
  test only. Pagination (`useTablePagination`) has `Pagination`'s gaps,
  and with `position` none the caller places its own `Pagination`.
  Filtering (`useTableFiltering`) covers text, number, single-choice and
  multi-choice columns through `TableColumn::filter` with a `TableFilter`, in place of
  Astryx's `searchConfig` field types and operators (PowerSearch); the
  date, time and tokenizer field types draw no control.
  `filters` holds one value per column key rather than a PowerSearch
  query, and the caller filters the rows it passes. A number filter in
  the popover drafts like the inline one: it reports a parsed number
  while typing and the number from before the edit when the draft cannot
  commit (Astryx's `useLiveNumberFilter`).
  Windowed rows (`useTableRowsVirtualization`) are `virtual_rows`: the
  table measures its first row rather than taking a `rowHeight`, and
  scrolls in the container around it rather than one of its own. It allows
  cells holding elements and a status column, for which Astryx builds
  every row, but trusts the caller to keep the rows as tall as the first.
  The caller says whether all or some rows are selected (`all_selected`,
  `some_selected`) and whether there is a `status_column`. Tables whose
  rows expand, nest or are grouped build every row, as in Astryx. Parity
  does not cover `virtual_rows`; headless tests compare them with `rows`.
  Windowed columns (`useTableColumnsVirtualization`)
  and cell `contextMenuActions` are not ported. `TableSelectionToolbar` takes the selected count and an `on_clear` handler rather than Astryx's
  `TableSelectionState`, as the caller owns the selected keys either way.
  A column divider is drawn as the right border of the column before it;
  between pixel-width columns, the first column takes half a divider more
  and the last half less, so each divider centers on the line Chrome
  centers it on (Chrome then paints it on the whole pixel after, half a
  pixel from GPUI's).
  Children-mode tables approximate CSS `table-layout: auto` by measuring
  shaped text widths. With column dividers, a row whose cells span
  columns draws its column edges up to about half a pixel off the other
  rows', as each cell's divider takes room the collapsed CSS border
  shares.
- `Link` has no `size`, `display` or `maxLines`, which Astryx forwards to
  `Text`, where they are not ported either. With an `href` it opens the URL
  with the platform, so `target`, `rel`, `download` and `referrerPolicy`
  are not ported.
- `Collapsible` opens and closes at once: `animatedLayout`, which glides
  the content after it and plays the revealed content's entrance, is not
  ported. Closing one does not move focus from its hidden content back to
  its trigger, as Astryx web does. A wrapped trigger label breaks lines as
  GPUI does (see the trailing-space wrap under `TextArea`).

### Coverage

<!-- coverage: generated by the readme_coverage_is_current test in crates/parity; refresh with UPDATE_README=1 cargo test -p astryx-parity readme_coverage -->
134 of 209 Astryx components are ported. For each, the Astryx props its
parity cases can set, and its other documented props, which are either not
ported (see above) or ported without a parity mapping yet:

| Component | Checked by parity | Other Astryx props |
| --- | --- | --- |
| `Button` | `label`, `variant`, `size`, `elevation`, `isLoading`, `isInterruptible`, `isDisabled`, `icon`, `isIconOnly`, `width`, `endContent`, `tooltip`, `href` | `type`, `name`, `value`, `form`, `children`, `onClick`, `clickAction`, `as`, `ref`, `target`, `rel` |
| `IconButton` | `label`, `icon`, `variant`, `size`, `elevation`, `isLoading`, `isDisabled`, `tooltip`, `isInterruptible`, `width`, `href` | `onClick`, `clickAction`, `type`, `name`, `value`, `form`, `as`, `target`, `rel` |
| `ButtonGroup` | `children`, `label`, `orientation`, `size`, `isDisabled`, `elevation` | `ref`, `xstyle`, `data-testid` |
| `ToggleButton` | `label`, `isPressed`, `size`, `elevation`, `isDisabled`, `icon`, `isIconOnly`, `pressedIcon`, `tooltip`, `value` | `onPressedChange`, `pressedChangeAction`, `isLoading`, `children`, `data-testid` |
| `ToggleButtonGroup` | `children`, `label`, `type`, `value`, `orientation`, `size`, `isDisabled` | `onChange`, `xstyle`, `data-testid` |
| `Badge` | `variant`, `label`, `icon` | none |
| `Token` | `label`, `size`, `color`, `icon`, `isDisabled`, `onRemove`, `onClick`, `href`, `description`, `endContent`, `isLabelHidden` | `xstyle` |
| `Kbd` | `keys` | `xstyle`, `className`, `style`, `ref` |
| `Blockquote` | `children`, `cite` | `xstyle` |
| `Code` | `children`, `color`, `size` | `ref`, `xstyle`, `className`, `style`, `data-testid` |
| `CodeBlock` | `code`, `language`, `title`, `hasLanguageLabel`, `hasLineNumbers`, `startLineNumber`, `highlightLines`, `hasCopyButton`, `endContent`, `isWrapped`, `maxHeight`, `size`, `width`, `container` | `isDiff`, `onCopy`, `onCopyError`, `tokenizer`, `syntaxTheme`, `highlightMode`, `isCollapsible`, `collapsibleThreshold`, `ref`, `xstyle`, `className`, `style`, `data-testid` |
| `AspectRatio` | `ratio`, `fit`, `children` | `shape`, `xstyle` |
| `Center` | `axis`, `width`, `height`, `maxWidth`, `minHeight`, `padding`, `paddingInline`, `paddingInlineStart`, `paddingInlineEnd`, `paddingBlock`, `paddingBlockStart`, `paddingBlockEnd`, `children` | `isInline`, `xstyle` |
| `EmptyState` | `title`, `description`, `icon`, `actions`, `isCompact` | `headingLevel`, `xstyle` |
| `Avatar` | `name`, `alt`, `size`, `shape`, `status`, `tooltip`, `href`, `onClick` | `src`, `fallbackSrc`, `as`, `target`, `rel` |
| `AvatarGroup` | `children`, `size`, `shape` | `ref`, `xstyle`, `data-testid` |
| `AvatarGroupOverflow` | `count`, `children`, `onClick` | `ref`, `xstyle` |
| `CommentPin` | `label`, `participants`, `size`, `threadCount`, `unreadCount`, `isHighlighted`, `isDisabled`, `onClick` | `xstyle` |
| `Banner` | `status`, `title`, `description`, `icon`, `isDismissable`, `dismissLabel`, `endContent`, `container`, `elevation`, `children`, `collapsible` | `onDismiss`, `xstyle` |
| `Toast` | `body`, `type`, `isAutoHide`, `autoHideDuration`, `endContent`, `onDismiss` | `isExiting`, `renderContent` |
| `Card` | `width`, `height`, `maxWidth`, `minHeight`, `children`, `padding`, `variant`, `elevation` | none |
| `Section` | `variant`, `width`, `height`, `maxWidth`, `minHeight`, `children`, `dividers`, `padding`, `paddingInline`, `paddingInlineStart`, `paddingInlineEnd`, `paddingBlock`, `paddingBlockStart`, `paddingBlockEnd` | `xstyle` |
| `Toolbar` | `label`, `startContent`, `centerContent`, `endContent`, `size`, `gap`, `orientation`, `variant`, `dividers` | `xstyle` |
| `TableSelectionToolbar` | `selection`, `startContent`, `centerContent`, `label`, `renderSelectionLabel`, `clearLabel`, `size`, `variant`, `dividers` | `gap`, `orientation`, `xstyle` |
| `Text` | `type`, `children`, `size`, `color`, `weight`, `display`, `maxLines`, `justify`, `hasStrikethrough`, `hasTabularNumbers` | `as`, `hasTruncateTooltip`, `wordBreak`, `textWrap`, `hasCapsize`, `id`, `xstyle` |
| `TimeInput` | `label`, `isLabelHidden`, `description`, `isOptional`, `isRequired`, `isDisabled`, `disabledMessage`, `value`, `isLoading`, `min`, `max`, `hasSeconds`, `hasClear`, `hourFormat`, `increment`, `placeholder`, `size`, `status`, `entryErrorBehavior`, `statusVariant`, `labelTooltip`, `width` | `onChange`, `changeAction`, `presentation`, `nativePicker`, `hasAutoFocus`, `onEntryErrorChange`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `Timer` | `startTime`, `format`, `type`, `size`, `color`, `weight` | `xstyle`, `className`, `style` |
| `Timestamp` | `value`, `format`, `timezoneID`, `autoThreshold`, `hasTooltip`, `tooltipEntries`, `isTimezoneShown`, `isLive`, `type`, `size`, `color`, `weight`, `href` | `as`, `target`, `rel` |
| `Calendar` | `mode`, `value`, `numberOfMonths`, `min`, `max`, `dateConstraints`, `maxRangeSpan`, `minRangeSpan`, `focusDate`, `hasOutsideDays`, `hasWeekNumbers`, `hasVariableRowCount`, `weekStartsOn` | `defaultValue`, `onChange`, `onFocusDateChange`, `handleRef`, `calendar` |
| `DateInput` | `label`, `isLabelHidden`, `description`, `isOptional`, `isRequired`, `isDisabled`, `disabledMessage`, `value`, `isLoading`, `min`, `max`, `dateConstraints`, `placeholder`, `size`, `status`, `entryErrorBehavior`, `statusVariant`, `labelTooltip`, `hasClear`, `numberOfMonths`, `weekStartsOn`, `format`, `width` | `onChange`, `changeAction`, `onEntryErrorChange`, `calendar`, `presentation`, `nativePicker`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `DateTimeInput` | `label`, `isLabelHidden`, `description`, `isOptional`, `isRequired`, `isDisabled`, `disabledMessage`, `value`, `isLoading`, `min`, `max`, `dateConstraints`, `hasSeconds`, `hourFormat`, `timeIncrement`, `timeOptionInterval`, `hasClear`, `placeholder`, `timePlaceholder`, `timeLabel`, `size`, `status`, `entryErrorBehavior`, `labelTooltip`, `numberOfMonths`, `weekStartsOn`, `width` | `onChange`, `changeAction`, `calendar`, `onEntryErrorChange`, `presentation`, `nativePicker`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `DateRangeInput` | `label`, `isLabelHidden`, `description`, `isOptional`, `isRequired`, `isDisabled`, `disabledMessage`, `value`, `isLoading`, `min`, `max`, `dateConstraints`, `maxRangeSpan`, `minRangeSpan`, `presets`, `hasClear`, `placeholder`, `size`, `status`, `statusVariant`, `labelTooltip`, `numberOfMonths`, `weekStartsOn`, `width` | `onChange`, `changeAction`, `presentation`, `calendar`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `ClickableCard` | `label`, `href`, `isDisabled`, `children`, `padding`, `variant`, `elevation`, `width`, `height`, `maxWidth` | `onClick`, `target`, `xstyle` |
| `SelectableCard` | `label`, `isSelected`, `value`, `isDisabled`, `children`, `padding`, `variant`, `elevation`, `width`, `height`, `maxWidth` | `onChange`, `xstyle` |
| `SelectableCardGroup` | `label`, `type`, `value`, `isLabelHidden`, `description`, `isDisabled`, `orientation`, `children` | `onChange`, `htmlName`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `Thumbnail` | `src`, `alt`, `label`, `onRemove`, `onClick`, `isLoading`, `isDisabled`, `showRemoveOn` | `xstyle`, `className`, `style`, `data-testid` |
| `Heading` | `level`, `type`, `weight`, `children`, `color`, `maxLines`, `justify`, `hasStrikethrough`, `style` | `accessibilityLevel`, `display`, `hasTruncateTooltip`, `wordBreak`, `textWrap`, `hasCapsize`, `id`, `xstyle`, `className`, `ref` |
| `Link` | `label`, `href`, `hasUnderline`, `isDisabled`, `isExternalLink`, `newTabLabel`, `onClick`, `tooltip`, `isStandalone`, `type`, `size`, `weight`, `color`, `maxLines`, `children` | `as`, `target`, `rel`, `download`, `referrerPolicy`, `display`, `ref` |
| `Switch` | `label`, `value`, `isLoading`, `isLabelHidden`, `description`, `isDisabled`, `size`, `disabledMessage`, `isOptional`, `isRequired`, `status`, `labelIcon`, `labelTooltip`, `labelPosition`, `labelSpacing`, `width` | `ref`, `onChange`, `changeAction`, `htmlName`, `onFocus`, `onBlur` |
| `CheckboxInput` | `label`, `isLabelHidden`, `description`, `value`, `isLoading`, `isDisabled`, `disabledMessage`, `isReadOnly`, `isOptional`, `isRequired`, `size`, `labelIcon`, `status`, `width` | `ref`, `onChange`, `changeAction`, `htmlName`, `onFocus`, `onBlur` |
| `Divider` | `orientation`, `label`, `variant`, `isFullBleed` | `xstyle` |
| `RadioList` | `label`, `value`, `children`, `isLabelHidden`, `description`, `orientation`, `isDisabled`, `disabledMessage`, `isRequired`, `isOptional`, `status`, `size`, `labelTooltip`, `width` | `onChange`, `htmlName`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle`, `ref` |
| `CheckboxList` | `label`, `children`, `value`, `onChange`, `isLabelHidden`, `description`, `isOptional`, `isRequired`, `density`, `hasDividers`, `isDisabled`, `disabledMessage`, `isReadOnly`, `status`, `width` | `changeAction`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `ProgressBar` | `label`, `value`, `max`, `isLabelHidden`, `hasValueLabel`, `variant`, `isIndeterminate`, `marks`, `isDisabled` | `formatValueLabel`, `xstyle` |
| `Skeleton` | `width`, `height`, `radius`, `index` | none |
| `Spinner` | `size`, `shade`, `label`, `aria-label` | `xstyle` |
| `StatusDot` | `variant`, `label`, `isPulsing`, `tooltip`, `icon` | `xstyle` |
| `FieldStatus` | `type`, `message`, `variant` | `id` |
| `NavIcon` | `icon` | none |
| `Breadcrumbs` | `children`, `separator`, `variant`, `label` | `xstyle` |
| `Citation` | `source`, `number`, `variant` | none |
| `Stack` | `direction`, `gap`, `padding`, `paddingInline`, `paddingInlineStart`, `paddingInlineEnd`, `paddingBlock`, `paddingBlockStart`, `paddingBlockEnd`, `isScrollable`, `width`, `height`, `maxWidth`, `minHeight`, `hAlign`, `vAlign`, `justify`, `align`, `wrap`, `children` | `as`, `xstyle`, `className`, `style`, `ref` |
| `Collapsible` | `trigger`, `children`, `defaultIsOpen`, `isOpen`, `isDisabled`, `chevronPosition`, `value`, `style` | `onOpenChange`, `animatedLayout`, `ref`, `xstyle`, `className`, `data-testid` |
| `CollapsibleGroup` | `type`, `defaultValue`, `value`, `hasDividers`, `density`, `chevronPosition`, `children`, `style` | `onChange`, `ref`, `xstyle`, `className`, `data-testid` |
| `HStack` | `gap`, `padding`, `paddingInline`, `paddingInlineStart`, `paddingInlineEnd`, `paddingBlock`, `paddingBlockStart`, `paddingBlockEnd`, `isScrollable`, `width`, `height`, `maxWidth`, `minHeight`, `hAlign`, `vAlign`, `justify`, `align`, `wrap`, `children` | `as`, `xstyle`, `className`, `style`, `ref` |
| `VStack` | `gap`, `padding`, `paddingInline`, `paddingInlineStart`, `paddingInlineEnd`, `paddingBlock`, `paddingBlockStart`, `paddingBlockEnd`, `isScrollable`, `width`, `height`, `maxWidth`, `minHeight`, `hAlign`, `vAlign`, `justify`, `align`, `wrap`, `children` | `as`, `xstyle`, `className`, `style`, `ref` |
| `StackItem` | `size`, `isScrollable`, `crossAlignSelf`, `children` | `as`, `xstyle`, `className`, `style`, `ref` |
| `Grid` | `columns`, `width`, `height`, `maxWidth`, `minHeight`, `gap`, `rowGap`, `columnGap`, `rowHeight`, `align`, `justify`, `children` | `xstyle` |
| `GridSpan` | `columns`, `rows`, `children` | `xstyle`, `className`, `style`, `ref` |
| `SegmentedControl` | `value`, `label`, `size`, `layout`, `isDisabled`, `disabledMessage`, `children` | `onChange`, `xstyle` |
| `TabList` | `value`, `size`, `layout`, `hasDivider`, `edge`, `isFullBleed`, `overflow`, `children` | `onChange`, `role`, `xstyle` |
| `List` | `children`, `density`, `hasDividers`, `reorderable`, `edge`, `edgeCompensation`, `header`, `listStyle`, `start` | `animatedLayout`, `xstyle` |
| `TreeList` | `items`, `density`, `variant`, `header` | `animatedLayout`, `xstyle` |
| `TextInput` | `type`, `label`, `value`, `size`, `isLabelHidden`, `description`, `isOptional`, `isRequired`, `isDisabled`, `isReadOnly`, `disabledMessage`, `isLoading`, `placeholder`, `labelTooltip`, `startIcon`, `status`, `statusVariant`, `hasClear`, `hasAutoFocus`, `width`, `enterKeyHint`, `autoCapitalize`, `hasAutoCorrect` | `onChange`, `changeAction`, `onEnter`, `onKeyDown`, `htmlName`, `autoComplete`, `inputMode`, `hasSpellCheck`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `TextArea` | `label`, `value`, `isLabelHidden`, `description`, `isOptional`, `isRequired`, `isDisabled`, `isReadOnly`, `disabledMessage`, `isLoading`, `placeholder`, `rows`, `maxLength`, `status`, `statusVariant`, `labelTooltip`, `startIcon`, `hasAutoFocus`, `size`, `width`, `enterKeyHint`, `autoCapitalize`, `hasAutoCorrect` | `ref`, `onChange`, `changeAction`, `htmlMaxLength`, `hasSpellCheck`, `onPaste`, `htmlName`, `onFocus`, `onBlur`, `autoComplete`, `inputMode`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `NumberInput` | `label`, `value`, `onChange`, `size`, `isLabelHidden`, `description`, `isOptional`, `isRequired`, `isDisabled`, `isReadOnly`, `disabledMessage`, `placeholder`, `labelTooltip`, `startIcon`, `labelIcon`, `status`, `entryErrorBehavior`, `statusVariant`, `min`, `max`, `step`, `isWheelEnabled`, `hasNumberSteppers`, `units`, `isIntegerOnly`, `hasClear`, `width`, `hasAutoFocus` | `onKeyDown`, `onEntryErrorChange`, `formatValue`, `htmlName`, `autoComplete`, `onFocus`, `onBlur`, `onEnter`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `Pagination` | `page`, `onChange`, `totalItems`, `totalPages`, `hasMore`, `pageSize`, `pageSizeOptions`, `variant`, `pageLabel`, `hasFirstLast`, `step`, `siblingCount`, `size`, `isDisabled`, `label` | `changeAction`, `getPageHref`, `as`, `onPageSizeChange`, `xstyle` |
| `Popover` | `children`, `content`, `placement`, `alignment`, `isOpen`, `width`, `padding`, `hasCloseButton`, `closeButtonLabel` | `anchorRef`, `onOpenChange`, `isEnabled`, `label`, `role`, `isModal`, `hasAutoFocus`, `hasLightDismiss`, `hasEscapeDismiss`, `presentation`, `xstyle` |
| `Tooltip` | `children`, `content`, `placement`, `alignment`, `focusTrigger`, `hasHoverIndication`, `isOpen` | `anchorRef`, `delay`, `hideDelay`, `touchTrigger`, `isEnabled`, `onOpenChange`, `isDefaultOpen` |
| `HoverCard` | `children`, `content`, `placement`, `alignment`, `focusTrigger`, `hasHoverIndication`, `isOpen` | `delay`, `hideDelay`, `touchTrigger`, `isEnabled`, `label`, `onOpenChange`, `isDefaultOpen`, `xstyle`, `className`, `style` |
| `Outline` | `items`, `activeId`, `label`, `density` | `onActiveIdChange`, `onNavigateStart`, `onNavigateEnd`, `offset`, `scrollContainerRef`, `hasScrollOnClick`, `xstyle` |
| `InfoTip` | `content`, `label`, `size` | `xstyle` |
| `Dialog` | `isOpen`, `onOpenChange`, `children`, `width`, `maxHeight`, `position`, `variant`, `purpose`, `padding`, `isInline` | none |
| `DialogHeader` | `title`, `subtitle`, `onOpenChange`, `startContent`, `endContent`, `endContentEdgeCompensation`, `hasDivider` | none |
| `AlertDialog` | `isOpen`, `onOpenChange`, `title`, `description`, `actionLabel`, `onAction`, `cancelLabel`, `actionVariant`, `isActionLoading`, `width`, `isInline` | none |
| `Drawer` | `isOpen`, `onOpenChange`, `label`, `children`, `side`, `width`, `experimental`, `hasScrim`, `purpose`, `padding` | none |
| `DrawerHeader` | `title`, `subtitle`, `onOpenChange`, `startContent`, `endContent`, `endContentEdgeCompensation`, `hasDivider` | none |
| `DropdownMenu` | `button`, `isMenuOpen`, `menuWidth`, `menuMaxHeight`, `header`, `footer`, `placement`, `alignment`, `onClick`, `hasChevron`, `children` | `renderTrigger`, `items`, `presentation`, `onOpenChange` |
| `MoreMenu` | `items`, `label`, `variant`, `size`, `icon`, `isDisabled`, `placement`, `alignment`, `isMenuOpen`, `onOpenChange` | `presentation`, `xstyle` |
| `ContextMenu` | `children`, `items`, `menuContent`, `menuWidth`, `size`, `label`, `onOpenChange`, `isDisabled` | `presentation`, `triggerXstyle`, `triggerAs` |
| `Overlay` | `content`, `children`, `showOn`, `isOpen`, `scrim`, `position`, `align` | `xstyle`, `className`, `style`, `ref` |
| `MediaTheme` | `mode`, `children` | `fallback` |
| `FormLayout` | `direction`, `defaultOptionality`, `defaultEntryErrorBehavior`, `children` | `xstyle` |
| `InputGroup` | `children`, `label`, `isLabelHidden`, `description`, `isDisabled`, `isOptional`, `isRequired`, `size`, `status`, `labelTooltip` | `xstyle`, `data-testid` |
| `InputGroupText` | none | `children`, `xstyle`, `className`, `style`, `ref` |
| `ScrollableArea` | `axis`, `label`, `role`, `width`, `height`, `maxWidth`, `minHeight`, `padding`, `paddingInline`, `paddingInlineStart`, `paddingInlineEnd`, `paddingBlock`, `paddingBlockStart`, `paddingBlockEnd`, `isFullBleed`, `children` | `overscroll`, `stickyContainment`, `xstyle` |
| `MetadataList` | `children`, `columns`, `label`, `maxNumOfItems`, `orientation`, `title`, `style` | `xstyle`, `className` |
| `Selector` | `label`, `options`, `value`, `onChange`, `hasClear`, `hasSearch`, `searchPlaceholder`, `emptyText`, `emptySearchText`, `placeholder`, `size`, `variant`, `isDisabled`, `isReadOnly`, `disabledMessage`, `isLabelHidden`, `description`, `labelTooltip`, `isOptional`, `isRequired`, `status`, `statusVariant`, `indicatorPosition`, `placement`, `isDefaultOpen`, `width`, `startIcon`, `isLoading` | `changeAction`, `htmlName`, `renderOption`, `renderValue`, `presentation`, `onClick`, `onFocus`, `onKeyDown`, `ref`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `MultiSelector` | `label`, `options`, `value`, `onChange`, `placeholder`, `size`, `variant`, `triggerDisplay`, `formatValue`, `maxBadges`, `hasSelectAll`, `selectAllLabel`, `hasSearch`, `searchPlaceholder`, `emptyText`, `emptySearchText`, `hasCreate`, `isDisabled`, `isReadOnly`, `disabledMessage`, `isLabelHidden`, `description`, `labelTooltip`, `isOptional`, `isRequired`, `isLoading`, `status`, `statusVariant`, `indicatorPosition`, `width`, `startIcon`, `hasClear`, `isDefaultOpen` | `changeAction`, `htmlName`, `renderOption`, `presentation`, `renderTrigger`, `handleRef`, `onOpenChange`, `onClick`, `onFocus`, `onKeyDown`, `ref`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `CommandPalette` | `isOpen`, `onOpenChange`, `searchSource`, `input`, `footer`, `renderItem`, `emptySearchText`, `emptyBootstrapText`, `value`, `label`, `width`, `maxHeight`, `isInline` | `onValueChange` |
| `CommandPaletteInput` | `placeholder`, `label`, `hasAutoFocus`, `endContent`, `value` | `onValueChange`, `onChange`, `xstyle` |
| `CommandPaletteList` | `children`, `label` | `xstyle` |
| `CommandPaletteGroup` | `heading`, `children` | `xstyle` |
| `CommandPaletteItem` | `value`, `children`, `onSelect`, `isHighlighted`, `isSelected`, `isDisabled` | `xstyle` |
| `CommandPaletteEmpty` | `children` | none |
| `CommandPaletteFooter` | `children` | `xstyle` |
| `Layout` | `content`, `header`, `footer`, `start`, `end`, `height`, `contentWidth`, `padding`, `children`, `defaultHasDividers` | `ref` |
| `LayoutHeader` | `children`, `hasDivider`, `height`, `label`, `padding`, `paddingBlockEnd`, `role` | `ref` |
| `LayoutContent` | `children`, `padding`, `isScrollable`, `label`, `role` | `ref` |
| `LayoutFooter` | `children`, `hasDivider`, `height`, `label`, `padding`, `role` | `ref` |
| `LayoutPanel` | `children`, `hasDivider`, `padding`, `isScrollable`, `label`, `role`, `width` | `resizable`, `ref` |
| `SideNav` | `header`, `topContent`, `children`, `footer`, `footerIcons`, `collapsible`, `resizable` | `handleRef`, `xstyle` |
| `SideNavHeading` | `heading`, `icon`, `headingHref`, `superheading`, `superheadingHref`, `subheading`, `subheadingHref`, `menu`, `headerEndContent` | `as` |
| `SideNavSection` | `title`, `subtitle`, `children`, `endContent`, `isHeaderHidden` | `xstyle` |
| `SideNavItem` | `label`, `icon`, `selectedIcon`, `isSelected`, `isDisabled`, `href`, `onClick`, `endContent`, `actions`, `children`, `collapsible`, `size` | `as` |
| `SideNavCollapseButton` | `collapsible`, `label`, `size`, `children` | `handleRef` |
| `Slider` | `label`, `value`, `min`, `max`, `step`, `orientation`, `valueDisplay`, `marks`, `minStepsBetweenThumbs`, `isDisabled`, `disabledMessage`, `isOptional`, `isRequired`, `isLabelHidden`, `description`, `status`, `labelTooltip`, `width` | `onChange`, `onChangeEnd`, `formatValue`, `htmlName`, `containerXstyle`, `containerClassName`, `containerStyle`, `controlXstyle`, `controlClassName`, `controlStyle` |
| `ResizeHandle` | `direction`, `position`, `isReversed`, `isDisabled`, `hasDivider`, `isAlwaysVisible`, `pillPlacement`, `label`, `resizable` | `children`, `xstyle` |
| `Table` | `data`, `columns`, `idKey`, `density`, `dividers`, `isStriped`, `hasHover`, `verticalAlign`, `textOverflow`, `plugins`, `rowIndexStart`, `rowCount`, `emptyState`, `children` | `virtualization`, `scrollWrapper`, `xstyle` |
| `Stepper` | `activeStep`, `children`, `orientation`, `onStepClick`, `label`, `density`, `indicatorPosition`, `horizontalOptions` | `xstyle` |
| `RadioListItem` | `label`, `value`, `description`, `align`, `isDisabled`, `startContent`, `endContent` | `aria-label`, `ref` |
| `CheckboxListItem` | `label`, `value`, `description`, `endContent`, `align`, `isDisabled`, `isLoading`, `isChecked`, `onCheck` | `aria-label` |
| `MetadataListItem` | `children`, `label`, `icon` | `xstyle`, `className`, `style`, `ref`, `data-testid` |
| `BreadcrumbItem` | `children`, `href`, `onClick`, `isCurrent`, `startIcon`, `menu`, `menuSize` | `as` |
| `Step` | `step`, `label`, `description`, `children`, `status`, `indicator`, `isDisabled`, `isOptional`, `endContent`, `density` | none |
| `AvatarStatusDot` | `variant`, `label`, `icon` | none |
| `SegmentedControlItem` | `value`, `label`, `isLabelHidden`, `icon`, `isDisabled` | none |
| `Tab` | `value`, `label`, `isLabelHidden`, `icon`, `selectedIcon`, `endContent` | `href`, `panelId`, `as`, `xstyle` |
| `TabMenu` | `label`, `options` | none |
| `ListItem` | `label`, `description`, `startContent`, `endContent`, `href`, `align`, `isDisabled`, `isSelected`, `itemKey` | `onClick`, `interactiveRef`, `target`, `rel`, `swipe`, `swipeActions`, `swipeBehavior` |
| `DropdownMenuItem` | `icon`, `label`, `description`, `href`, `isDisabled`, `endContent`, `hasCloseOnSelect`, `variant` | `onClick`, `target`, `rel`, `xstyle`, `ref` |
| `ContextMenuItem` | `icon`, `label`, `description`, `href`, `isDisabled`, `endContent`, `hasCloseOnSelect`, `variant` | `onClick`, `target`, `rel`, `xstyle`, `ref` |
| `DropdownMenuCheckboxItem` | `label`, `description`, `icon`, `value`, `isDisabled`, `hasCloseOnSelect`, `endContent` | `onChange`, `ref` |
| `DropdownMenuRadioGroup` | `value`, `onChange`, `label`, `hasCloseOnSelect`, `children` | `ref` |
| `DropdownMenuRadioItem` | `value`, `label`, `description`, `icon`, `isDisabled`, `endContent` | `ref` |
| `DropdownMenuGroup` | `title`, `children` | `xstyle`, `className`, `style`, `ref` |
| `DropdownMenuDivider` | none | `xstyle` |
| `DropdownMenuSubMenu` | `label`, `icon`, `description`, `children`, `isDisabled`, `hasSpinner`, `menuWidth`, `onOpenChange`, `presentation`, `delay`, `hideDelay`, `header`, `footer` | `menuDataTestId`, `xstyle`, `ref` |
| `TableHeader` | `children` | `xstyle` |
| `TableBody` | `children` | `xstyle` |
| `TableFooter` | `children` | `xstyle` |
| `TableRow` | `children`, `isHeaderRow` | none |
| `TableCell` | `children`, `colSpan` | `scope`, `headers`, `rowSpan`, `contextMenuActions` |
| `TableHeaderCell` | `children` | `scope`, `contextMenuActions` |
| `SelectorOption` | `label`, `icon`, `description`, `layout`, `endContent` | `ref` |
<!-- coverage end -->

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option. Astryx-derived material is MIT,
© Meta Platforms, Inc.; see [NOTICE](NOTICE).
