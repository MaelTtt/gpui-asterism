# Known gaps

## Closed by a later GPUI

What to look at again when GPUI is updated from 0.3.0 (as of December 2026).

| GPUI change | State | What it closes here |
| --- | --- | --- |
| [#359](https://github.com/zed-industries/gpui/pull/359) | merged | variable fonts drawn at one weight, and fallback fonts skipped for their weight, on Linux |
| [#648](https://github.com/zed-industries/gpui/pull/648) | merged | a view embedded with `Entity::cached` is drawn anew with everything in it |
| [#1028](https://github.com/zed-industries/gpui/pull/1028) | open | fingers resting on a touchpad cannot stop a coast on Wayland; the coasting in `scroll_chain.rs` must then go, or content coasts twice |
| [#851](https://github.com/zed-industries/gpui/pull/851), [#454](https://github.com/zed-industries/gpui/pull/454) | open | a pressed `Button` that does not shrink, a `Dialog`, `Popover` or `Tooltip` that does not grow, a `BottomSheet` that is not scaled |
| [#999](https://github.com/zed-industries/gpui/pull/999), [#1020](https://github.com/zed-industries/gpui/pull/1020) | open | no blur behind the composer of a `ChatLayout` |

No pull request was found for group opacity, clipping to rounded corners,
masks or slanting a font without italics.

## Across components

- A box given both a width and a smaller max width (a `Center` or `Stack`)
  lays out at the max width, but a container sized by its content still
  makes room for the full width; Chrome sizes the container to the clamped
  width.
- GPUI's Linux text system (cosmic-text) picks the installed face nearest
  the requested weight and never sets a variable font's weight axis, so
  stacks prefer families that ship static faces. With only a variable family
  installed, every weight draws as the face's default, usually regular.
- On Linux, an installed font with the name of a bundled one is drawn in its
  place at the weights it has, where a browser prefers the web font: GPUI
  takes the first face of that name, and installed ones come first. It shows
  where the two are different versions of the font.
- GPUI rounds a border's width to the nearest device pixel, where a browser
  rounds it down: at a display scale of 1.75, a 1px border is two device
  pixels wide and a browser's one. `Card`, `Table`, the drawers and the
  borders a theme's component rules set do round down.
- GPUI gives a screen reader an element that has an id and a role, and a
  plain string has neither. Every text a component draws is read, on its own
  or in its control's name, value or description (a test walks each gallery
  page and template for it); a string passed as the child of a `Card` or of
  your own element is not, where a browser reads every text on the page. Use
  `Text` for it. An "Optional" marker is read after the label rather than as
  part of the field's name.
- The current page, step or date, a busy or invalid control and what a
  button opens (`aria-current`, `aria-busy`, `aria-invalid`,
  `aria-haspopup`) reach screen readers on Windows only: AccessKit, GPUI's
  bridge to them, does not pass these on under Linux and macOS, though
  "Loading" and an error's message are announced on all three. These
  announcements are tested by what the components hand to GPUI, not with a
  screen reader.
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
- GPUI cannot transform an element, so a pressed `Button`, or a pressed
  secondary or ghost trigger of the selectors, does not shrink to 98% as on Astryx web; it looks as Astryx's does under reduced motion
  (the pressed overlay alone). Its parity cases press it with reduced motion.
- Text is selectable only where `Text::selectable` or `Heading::selectable`
  asks for it, and not when `max_lines` cuts it. The words components draw
  themselves (a label, a table's text cells) are not. Copying trims the
  spaces around the selection, as GPUI Kit's own shortcut does.
- The tooltip with the full text of a `Text` or `Heading` cut by `max_lines`
  opens under the pointer only, not when a cut `Link` takes keyboard focus.
  A screen reader reads the full text either way.
- On Linux, GPUI does not apply a font's kerning between a space and the
  letters beside it, so text after such a pair sits up to a pixel right of
  Chrome's. The text components draw keeps it in a font whose no-break space
  is its space, as Fustat (Gothic) is; Outfit and Playwrite US Trad, and any
  text an app gives GPUI itself, go without. Kerning is lost in every font
  where a line may break inside a word, as after the hyphen of "us-east",
  which moves what follows by under a pixel. A text cut short, as a
  `ChatToolCalls` target or a `Token` label, can lose one more character to
  it.
- A word too long for its line breaks onto the next one, where a browser
  lets it run out of its box unless the component says otherwise.
- Italic text slants in the fonts themes set text in. In those of their
  headings, code and display text (Fraunces, Montserrat, JetBrains Mono and
  the like) it stays upright, where a browser slants it: they come without
  italics, and GPUI does not make them up.
- On Linux, GPUI draws a character the font lacks with a fallback family
  only if that family has a face of the text's exact weight. An arrow in
  medium or semibold Poppins text skips Liberation Sans, which is regular or
  bold, and can come out in a monospace font. `Kbd`, and the arrow of a
  `TopNavMegaMenuFeaturedCard`'s link, ask for a weight their fallback has,
  as does text that runs right to left in `Markdown`; other text an app writes with such characters does not.
- On Linux, GPUI gives a mark on its own no script, where Chrome takes it for
  Latin text. A `«` alone in Fustat (Gothic), which has another one for Latin,
  sits a pixel lower than Chrome's.
- An underline breaks off around the letters that cross it, as Chrome's
  does, only where the component can read the font's outlines, which GPUI
  does not give: in the bundled fonts, and on Linux in installed ones. It
  runs through the letters of a font the app adds to GPUI itself, and of an
  installed font on macOS and Windows.
- A browser sizes an input nothing else sizes, such as a `TextInput` or a
  `Typeahead` without a width in a row, by its font's average and widest
  characters. GPUI does not tell the average, so it is read from the font's
  file: exact in the bundled fonts, and on Linux in installed ones. For a
  font the app adds to GPUI itself, and an installed one on macOS and
  Windows, the width comes from a digit's, some pixels off a browser's.
- Selected text in a field is marked with the theme's muted accent, where
  Astryx leaves it to the browser: Chrome marks it in its own blue. Parity
  has no field with selected text for that reason: a case that focuses one
  with a value presses End, as Tab selects it (a real Tab in Chrome too,
  though not the script focus the web side takes).
- A right-click on a field's text opens a `ContextMenu` with Cut, Copy, Paste
  and Select all, one on other text while some is selected a Copy, and one on
  a `Link` with an address or a link of a `Markdown` a Copy link, where Astryx
  leaves them to the browser's menu, which also has Undo, spelling and the
  like. An app's own `ContextMenu` around text or a link opens instead, but
  not instead of a field's menu.
- After a focused control goes away by its own press (a dismissed `Banner`, a
  removed `Token`), a browser's next Tab goes on from where it was. GPUI
  remembers no such place, and Tab starts again at the window's first
  control. An app can focus what should come next itself.
- Text the components draw wraps and centers as Chrome's does. Right-to-left
  text in a left-to-right layout, and any text an app gives GPUI itself,
  wraps as GPUI does: a word
  that fills a line up to the space after it goes to the next line, and a
  centered line sits half a space left, as GPUI counts the space it broke at.
- GPUI scrolls every container under the pointer and jumps three lines
  per mouse-wheel step. `ScrollableArea`, `Stack`, `Layout`, `SideNav`,
  `TabList` and `Table` scroll as a browser does instead: only the
  innermost container that still moves, a wheel step gliding over 150 ms
  (at once under reduced motion), a touchpad following the fingers. Apps get
  the same for their own containers with `ContainScroll::contain_scroll`;
  something that takes the wheel for a container (a cover over live
  content) shares its `ScrollGlide` (`contain_scroll_with`,
  `ScrollGlide::scroll`).
- On Wayland, GPUI does not say when fingers leave a touchpad, which is when
  an app starts the momentum macOS and Windows send themselves. These
  containers let the content coast on from the last move, slowing down as
  Chromium's does, so fingers that stop dead and stay down let it coast too,
  until they move again. Putting them back down does not stop it; a move, a
  click or a key that scrolls does. GPUI does not pass on when Wayland timed
  a move either: the content follows by when each one arrives, 5 ms behind.
  On X11, GPUI reports a touchpad as a mouse wheel, so there it glides by
  steps.
- Built-in text follows the locale's language but not its direction: an
  Arabic or Hebrew locale does not turn the layout right to left; setting
  gpui-base's `LayoutDirection` does. The components then mirror their rows,
  insets, borders, corners and text; a plain `div()` of an app's own does
  not, a `Stack` does. What is typed in a one-line field starts at the right, but its line is ordered
  by its first letter, so a final mark stays right of Latin text where a
  browser puts it on the left. gpui-base's multi-line editor (`TextArea`,
  `ChatComposerInput`) sets each line by its first letter too: Hebrew and
  Arabic start at the right, Latin text at the left, where a browser keeps
  all of it at the right; its lines also break 10 pixels early there. A
  `TimeInput` too narrow for its text cuts 3 pixels of its start. An
  underline runs through the tails of Hebrew and Arabic letters a fallback
  font draws, whose outlines GPUI does not give; a Hebrew heading in Matcha, whose
  script font has no Hebrew, comes out in a slightly different weight than
  Chrome's (cause not established); and parity cannot compare
  joined Arabic letters, which it measures one by one. Most of
  the components match Astryx on a right-to-left page in every case:
  `cargo xtask parity all --rtl` shows which. Beside the text above, what is
  left is under a pixel, from widths GPUI rounds. Ordinal plural
  categories are English's in every locale (no ported message uses them), and plural and number rules cover Astryx's locales only; any other
  language counts as English does.

## By component

- `AlertDialog` has no touch presentation (Astryx's under a coarse
  pointer: iOS's 320px phone width, the alert scaling in and fading out,
  a press sliding across the actions), as GPUI reports no pointer type.
  Its `width` is in pixels, where Astryx also takes a CSS length, and its
  inline preview is not announced as a group.
- `AppShell` always fills its parent and scrolls its content: `height="auto"`,
  which lets the page grow and scroll, has no counterpart, as a GPUI window
  does not scroll. Its breakpoints are Astryx's default widths, not a
  theme's own (`widthBreakpoints`, which no bundled theme sets). Tab stops
  on overflowing content before the controls in it, where Astryx moves on
  to the first one when it is a link or button. In a narrow window, a top
  bar that is no `TopNav` stays as it is and has no button of its own for
  the drawer: add a `MobileNavToggle` to it. The first frame already knows
  the window's width, so there is no `defaultIsMobile`.
- `AspectRatio`'s `ellipse` shape is not ported: GPUI clips to rectangles
  only, so it cannot clip content to an ellipse. Its `cover` and `contain`
  stretch children that have no size of their own, where Astryx sets every
  child to the box's size; an image needs its own object fit.
- `Avatar` draws `src` and `fallback_src` with GPUI's image element, falling
  back to the initials or icon while an image loads or when it fails; parity
  does not compare image pixels, so its cases cover initials, the icon, the
  status dot and shapes. A link avatar opens with the platform, so `as`,
  `target` and `rel` are not ported. Parity gives the
  status dot's icon a `Spinner`: a text glyph there sits up to 1.5px above
  Chrome's in the themes on Liberation Sans, from the same font metric
  rounding as other text.
- `AvatarGroup` moves focus between clickable faces with GPUI Kit's
  `Toolbar`, so such a group announces itself as a toolbar rather than a
  group. It is one Tab stop, as in Astryx, though assistive technology is
  told of each face as a stop of its own (`one_stop.rs` answers Tab for the
  group, as GPUI cannot take a stop from an element it is given). Astryx's
  keyboard hint is the toolbar's accessible description.
- `Banner`'s edge compensation pulls in a ghost `Button` passed as
  `end_content` directly, not one wrapped in another element.
- An element in a `Blockquote`'s cite whose line is taller than the cite's
  supporting text, such as a `Link` (which draws body text), can make the
  cite a pixel shorter than on Astryx web in some themes. Chrome aligns the
  element's baseline with the cite's own line and grows the line to fit
  both; GPUI's layout has no text baselines, so the cite is as tall as the
  element.
- `Breadcrumbs` takes text separators only, and opens an item's URL with
  the platform (no `as`). An item's
  `menu` takes `DropdownMenu` rows rather than Astryx's data objects. Its focus parity cases show a
  lone item: the ring, 5px out, crosses a neighboring separator 4px away,
  which the comparator reads as that separator's ink.
- `Button`'s `click_action` takes a GPUI `Task` where Astryx's
  `clickAction` takes a promise. Parity covers `isInterruptible` at rest
  only: its web side turns animations off, which leaves Astryx's delayed
  content hide unapplied, so the held-back spinner of an action's or an
  interruptible button's loading is checked by headless tests instead. It
  has no form props (`type`, `name`, `value`, `form`) and no tooltip
  showing a cut label on keyboard focus. With an `href` it opens the link
  with the platform, so `target`, `rel` and `as` are not ported.
- `ButtonGroup` moves focus with GPUI Kit's `Toolbar`, with `AvatarGroup`'s
  gaps: it announces itself as a toolbar rather than a group. In a
  `Toolbar`, Tab goes on from the group to the toolbar's next control, since
  the arrow keys stay in the group. A disabled group's
  buttons leave the tab order, as a disabled `Button` does, where Astryx
  keeps the group's one stop. The touch presentation (a press that slides
  across the buttons, grown touch targets) is not ported. Its parity cases with solid
  members declare a `fuzzy` allowance: in matcha, chocolate and stone,
  Chrome and GPUI antialias the curves of several rounded solid buttons,
  and the white divider along them, differently enough that together they
  exceed the screenshot budget. In light chocolate and matcha a pixel of the
  destructive buttons' divider passes that allowance too: GPUI thins a border
  on one side of a box where it follows a rounded corner.
- `Calendar` shows the Gregorian calendar only: Astryx's `calendar` prop
  (Buddhist, Hebrew, Islamic and others) is not ported. It is always
  controlled, like the other inputs here, so Astryx's `defaultValue` has no
  counterpart: a date picked shows once the app passes it back. Four Persian
  month names lack the hamza Chrome writes, as ICU4X's data omits it. A
  disabled day takes no focus from a click, where Astryx's does. A
  theme's hover rules for the `calendar-nav` target are not read.
- `Card` clips what overflows it inside its border, as Astryx's does, but
  with GPUI's rectangular clip, so content reaching into a rounded corner
  is not cut along the curve. A card with a fixed height clips its
  content where Astryx's scrolls (`overflow: auto`).
- A disabled `ChatComposer` fades what its slots hold layer by layer, as
  GPUI has no group opacity: in y2k's dark mode the Stop button's fill shows
  through its border and icon.
- `ChatComposerDrawer` cuts the focus outline of its handle with the same
  rectangular clip, so the ends of the outline's top line show past the
  drawer's rounded corners.
- `ChatComposerInput` cuts a chip to its line, because GPUI Kit clips an
  inline token there. In a theme whose `Badge` is taller than a line
  (butter, matcha, y2k), Astryx's chip reaches over the lines beside it once
  the text has several; parity covers chips on one line, where the two match,
  and has no case for chips in wrapping text.
  A word that fills a line up to the space after it wraps, as in `TextArea`.
  The highlighted item of a menu is announced as keys move to it, as in
  `CommandPalette`. The value given is shown at each frame: a caller that
  stores `on_change`'s value later than the next frame loses what was typed
  in between, where Astryx waits for it. `on_key_down` returns whether it
  dealt with the key, for `preventDefault`; `paste_limit` and `paste_token`
  stand for `pasteAsToken`.
- `ChatLayout` does not blur the messages that pass behind its composer, as
  GPUI has no backdrop filter: they fade into the color behind the layout
  around it. It always scrolls
  by itself (`scrollRef` is not ported), and does not make room for a
  software keyboard. GPUI does not say when a scroll ends, so it follows
  again 150ms after the last move to the bottom. It tells a new message by
  the id of the last `ChatMessage` drawn. The focus outline of
  `ChatLayoutScrollButton` does not show, as in Astryx, whose pill clips it.
- `ChatLayout`'s scroll button follows the distance to the end as messages
  grow, once the reader has scrolled up, and never shows while the layout
  follows them; Astryx's updates on the next scroll, and flashes while its
  scroll catches up with a long message.
- `ChatMessageList` announces a new message by its text, and by its sender
  ("Message from assistant") except on macOS. `on_scroll_to_top` is
  Astryx's `scrollToTopAction`, without a parity case. The list does not
  follow new messages by itself, as Astryx's leaves that to `ChatLayout`.
- `ChatSystemMessage` takes plain text only.
- `ChatTokenizedText` reads and copies a token drawn by the caller as its
  value, not as the text drawn. Parity covers tokens shown as badges only.
- `ChatToolCalls` shows an error's message in a `Tooltip`, where Astryx has
  the browser's own `title`. A call's place in the list tells it from the
  others unless it has a `key`; Astryx derives one from what the call says,
  so there a detail closes when the status changes. Parity does not cover
  an open detail, which takes a press.
- A disabled `Checkbox` leaves the tab order, as a disabled `Switch` does
  (GPUI Kit's checkbox takes it out), so its disabled message shows on hover
  only and centers on the box and label, where Astryx anchors it on the box.
  `changeAction` and its
  optimistic value and `htmlName` are not ported, `label_icon` takes an
  element rather than a semantic icon name, and the touch hit area around
  the box is not ported.
- `CheckboxList` has no `changeAction` (Astryx's optimistic async change
  with a spinner on the toggled item; set an item's `loading` instead) and
  takes no part in form submission, so `required` only marks the label.
  Items take a plain-text label.
- `Citation` opens its URL with the platform, so `target` and `rel` are
  not ported, and it shows no native `title` tooltip on hover. Astryx gives
  a linked citation no focus style, which leaves Chrome's default outline;
  this one draws the theme's focus ring, and parity has no focus case. Its
  `src` image is drawn with GPUI's image element and, as with `Avatar`,
  parity does not compare image pixels; its icon cases use an element.
- `Icon` has no `variant`: none of the published themes draws a second set.
  It does not read an app theme's rules on Astryx's `icon` target (a color, or
  a size of its own per size name), which no published theme has either. Its
  SVGs draw in one color, as GPUI draws every SVG; parity compares the theme's
  icons only.
- `ClickableCard` tells a click on a control inside it from one on its
  surface by whether a focusable element took the press first (GPUI's
  `prevent_default` on mouse down), where Astryx looks for an interactive
  ancestor of the click target: a control that is not focusable passes its
  click on to the card. Its hover and press tints change at once, with no
  `--duration-fast` fade, and it has no touch press (Astryx's press
  controller). It has no `target`, and Ctrl or Cmd-click is an ordinary
  click: GPUI opens every link in the system browser.
- `CodeBlock` colors every language Astryx has a grammar for by its name. Some
  are modules an app passes there (`CodeBlock/languages`, and Markdown's
  `codeLanguages`): Dockerfile, GraphQL, Java, Lua, Objective-C, PowerShell,
  Ruby, Thrift and TOML. They need nothing here. A collapsed block's code opens and closes by its height alone.
  An app's own is a `CodeLanguage`. Per-block syntax themes are not ported, and a theme's own rules for the header, title or copy button (no bundled
  theme has any) are not read. A raw string is not read as one string when
  it opens with more than four `#` in Rust or three in Swift, more than three
  `=` in Lua, or with a delimiter of its own in C++. A copy cannot fail in GPUI, so
  there is no `onCopyError`. Only the lines in view are laid out, but wrapped
  code is laid out whole, so a very long file scrolls faster unwrapped.
  Wrapped code breaks as
  described under `TextArea`, and its parity cases avoid that edge. GPUI
  rounds a line's height to a whole pixel, so several lines of `sm` code can
  stand slightly apart from Chrome's; the `sm` parity cases have one line.
  The focus ring follows the block's rounded corners, where Chrome cuts a
  square ring along them.
- `animatedLayout` is a switch, `animated_layout`, on `Collapsible`,
  `CollapsibleGroup`, `List`, `TreeList` and `Table` (its detail panels),
  where Astryx passes a handle for a container: what comes after them moves
  because their height changes, so content placed beside or before them, such
  as in a centered column, moves with the layout too. A detail panel folds
  away only if the app still gives it to its collapsed row
  (`TableRow::detail`). Parity compares states at rest, so headless tests
  cover the motion. A row removed from a `List` disappears at once while
  the others close the gap, where Astryx folds it away: GPUI keeps nothing of
  an element that is no longer rendered.
- `CommandPalette` announces the highlighted command as keys move to it:
  Astryx points the search field at it (`aria-activedescendant`), and GPUI
  allows that only for an element inside the focused one. When a
  search finds nothing it announces "No results", also when
  `empty_search_text` shows something else. A `CommandPaletteItem` with
  content of its own needs an `aria_label`. A search's task has no error to report, so one that fails answers with an
  empty list. Its `width` and `max_height` are in pixels, where Astryx also
  takes a CSS length. A `CommandPaletteInput` outside a palette fills the
  width it is given, and has none of its own, where a browser gives a text
  field one. `highlight_first` is an addition Astryx lacks.
- A `CommentUser`'s `kind` and `href` only matter to Astryx's Comments
  family, which is not ported.
- `ComplexSelector` leaves the value to the app, where Astryx's hands it to
  the content with a function that changes it (`value`, `onChange`,
  `changeAction`). Its trigger shows text only (`triggerLabel` and
  `placeholder` take any content in Astryx), and it takes no trigger of your
  own (`renderTrigger`): use `Popover`. `open` and `on_open_change` stand in
  for `handleRef`. Disabling it closes an open popup, which Astryx leaves
  open with its choices ignored.
- `ContextMenu` has no bottom-sheet presentation and no long press, as
  GPUI reports no touch input (`presentation` is not ported), and
  `triggerAs` is not ported (GPUI has no inline elements). A disabled
  context menu passes the right-click to what is under it, where a
  browser shows its own menu. The menu opens as the right button goes
  down, as Chrome's `contextmenu` event does on Linux and macOS (Windows
  fires it on release). Its rows are passed as entries rather than
  Astryx's `items` data objects.
- `DateInput` is Astryx's mouse and keyboard field only: the bottom sheet
  with month and year wheels and the browser's own date field, which Astryx
  shows on touch screens, are not ported, nor are calendars other than the
  Gregorian. Astryx hands text its own rules cannot read to the browser's
  `Date` as a last resort; here that text is an invalid date. The rules
  themselves are tested against Astryx's parser in all of its locales. It
  posts no form value (`htmlName`) and takes no `changeAction`, and its text
  is not announced as opening a dialog. Without a width the field is as wide as its container gives it,
  at least 180px, where Chrome makes room for 20 characters.
- `DateRangeInput` has the calendar popover only: the bottom sheet of
  scrolling months, which Astryx shows on touch screens, is not ported, nor
  are calendars other than the Gregorian. A preset holds its range, where
  Astryx's works one out on each render (`getRange`): build the presets as
  you render for one that follows today's date. It takes no `changeAction`.
- `DateTimeInput` is Astryx's mouse and keyboard field only: the bottom
  sheet and the browser's own date and time fields (`presentation`,
  `nativePicker`) are not ported, nor are calendars other than the
  Gregorian. It takes no `changeAction` and whole minutes for
  `timeIncrement` and `timeOptionInterval`. What `DateInput` and
  `TimeInput` do not hand to screen readers, it does not either. The
  highlighted preset time is announced as a key moves to it rather than
  given as the text's `aria-activedescendant`, which GPUI takes only from
  an element inside the focused one, and the list is in a layer of its own.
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
  Focus goes to the dialog itself as it opens, where Astryx's goes to its
  title or, without one, to the first control: Tab reaches that control.
- `BottomSheet` follows Astryx's mouse and pen drags. Its touch drags
  (UIKit's rubber band and release), the room it makes for an on-screen
  keyboard, haptics, a device's safe area and `BottomSheetSwitcher` with
  its `sheetId`, which Astryx deprecates, are not ported. A sheet under
  another moves up and gets narrower, its content cut at the sides, where
  Astryx scales it down whole (GPUI cannot scale an element). When one
  takes another's place the old one slides out as the new one slides in,
  where Astryx lines them up and fades the old one. A sheet caught while
  it settles is held where it is, where Astryx's jumps to its stop. Its
  heights and `padding` are in pixels or a share of the window, where
  Astryx also takes any CSS length and a spacing step.
- `Drawer` is not a native `<dialog>`: without a scrim it is a panel drawn
  over the page that leaves the page usable. Escape closes the panel that
  has focus or, with focus outside them all, the one opened last, where
  Astryx keeps one stack of open layers so only the topmost closes. A
  narrow window is one 640 pixels wide or less, as Astryx's mobile
  breakpoint, but the drawer keeps no room for a device's safe area at
  its bottom edge. Its `width` and `padding` are in pixels, where Astryx
  also takes a CSS length and a spacing step. A drawer holding a
  `DrawerHeader` inside a `Layout` is named by its `label`, as Astryx's.
- `DropdownMenu` fades and slides in as `Popover` does. There is no
  bottom-sheet presentation (`presentation`) and no `items` data array
  (rows are passed as children). A sub-menu's `Adaptive` presentation
  flies out, as Astryx's does on a pointer device; GPUI has no touch-only
  mode to drill in from. Disabled rows stay reachable by arrow keys and
  typeahead, as Astryx's do.
- `FieldStatus` on its own announces its message only with an `id`, which
  tells it from others, where Astryx's always does; a control cannot point
  at it (`aria-describedby`). It also appears at once, without Astryx's
  slide-down entry, which a field's own status plays when the field was on
  screen before it. Alone, an attached status paints over the control above
  it as on the web, where a field keeps its control on top; the docs show
  the reversed column that does the same.
- `FormLayout`'s horizontal-labels layout gives only fields (text
  inputs, text areas, number inputs, selectors, sliders and radio lists)
  their two cells; anything else takes a whole row, where Astryx's grid
  puts it in the next cell. GPUI's grid has only equal columns, so the
  label column is as wide as the widest label measured on the frame
  before: the first frame lays each label out at its own width. Labels
  in it do not wrap. Its `defaultEntryErrorBehavior` is read
  by `DateInput`, `TimeInput` and `DateTimeInput`; a `NumberInput` shows its entry error at Enter or blur
  under both values. A form's default optionality sets only which marker a label
  shows: a field is announced as required only with its own `required`.
- `Grid` lays its tracks out with GPUI's grid, which has no `auto-fill`,
  `auto-fit`, `grid-auto-rows` or `justify-items`: responsive columns are
  counted in the width the grid was laid out at the frame before (or the
  width its style fixes), so a grid without a fixed width draws its first
  frame at its cap (or one column), a row height sizes as many explicit
  rows as its items take, and justified items sit in a flex cell. It takes
  an id for that width.
- `HoverCard` is built on `Tooltip` and shares its gaps, except that, as
  in Astryx, any focus opens it, a click's included. Beside its trigger, a
  card too wide for the room there goes to the other side, where Astryx's
  first wraps its text (a `Tooltip` does here too). Its accessible name
  (`label`) is not ported: GPUI's accessibility tree cannot name the
  card's popup apart from its trigger.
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
- `InputGroup` takes `TextInput`, `NumberInput`, `DateInput`, `TimeInput`, `Typeahead`,
  `Tokenizer`, `Button` and `InputGroupText` members; `Selector` and `MultiSelector`
  do not join it, nor do `DateRangeInput` and
  `DateTimeInput`, as on Astryx web. A focused button's ring shows over the
  input after it, but that input still covers the last pixel of the button's
  fill: GPUI has no z-index in flow, and takes the Tab order from the order
  elements paint in, so a member's border and ring paint over the row while
  the member itself paints in place.
- `TitleBar` and `MenuBar` are extras with no Astryx counterpart, so no parity
  case covers them. They were tried in a real window on Linux only (labwc, by
  keyboard); dragging and resizing by pointer, GNOME, macOS and Windows were
  not. A window `TitleBar` frames on Linux has a border but no shadow or
  rounded corners. The menus have no underlined access keys (Alt-F).
- `Kbd` reaches screen readers ("Command + K", spelled out as on Astryx
  web) only when given an `id`: GPUI leaves elements without one out of its
  accessibility tree, and two identical shortcuts side by side would share a
  derived one, which GPUI rejects. A key whose glyph the body font lacks (⌫ ⇥ ↵)
  falls back to another font as in Chrome, but parity only moves GPUI's
  baseline onto Chrome's for a case drawn with one font, so each parity case
  holds keys of one font. The arrow keys have no parity case:
  Chrome spreads an arrow's one-pixel shaft over two device rows and GPUI
  snaps it to one, which moves the measured ink bounds by up to 5px.
- `Layout`'s regions take a `role` and `label` for screen readers, and a
  scrolling content or panel whose content overflows becomes a named group
  as in Astryx; GPUI exposes no node for a label without a role, so a label
  alone names only such a scroll region. Parity cannot see the accessibility
  tree, so a unit test covers the role a region takes. Its `padding` and the
  regions' are in pixels, where Astryx takes a step of the spacing scale.
  Its content gets as narrow as its panels leave it; Astryx's keeps the
  width of its longest word and makes the layout wider than its place.
- `Text` takes links among its words (`link`, `text`), not other elements.
  GPUI starts an element on a device pixel, so such a link sits up to half a
  one away from where Chrome has it. One wider than the text runs past its
  edge, where the web wraps it inside the link; `max_lines` does not cut a
  text with links.
- `Link` has no `display`. With an `href` it opens the URL with the platform,
  so `target`, `rel`, `download` and `referrerPolicy` are not ported.
- `List` has no swipe actions
  (`swipe`) or nested-control ownership (`interactiveRef`), and link rows
  open with the platform, so `target` and `rel` are not ported. Its
  `virtual_items`, which Astryx's `List` has no equivalent of, give every row
  the first one's height, never glide, and build every row in a reorderable
  list. Reordering
  has no touch press-and-hold, drops a row on the theme's move curve
  (`animated_layout`) rather than a spring, and scrolls near an edge only the
  containers of this library and those with `ContainScroll`. A disabled button or link row leaves the
  tab order, where Astryx web keeps it reachable with `aria-disabled`:
  GPUI Kit's button takes a disabled button out of the tab order itself. A text
  header names the list for screen readers; GPUI has no relations, so it is
  copied as the list's label rather than referenced (`aria-labelledby`), and
  a header built from other elements names nothing.
  A cut label keeps the spaces and punctuation before its ellipsis, as
  Chrome does; GPUI's own truncation drops them, so List and
  SegmentedControl draw their own.
- `Markdown` has no plugins (`plugins`, `inlinePlugins`). Of Astryx's `components` it takes
  elements of your own for code (`render_code`, which may leave some to it),
  math (`render_math`) and images (`render_image`), and none for its text:
  links, headings, paragraphs, quotes, rules, citations. Such an element keeps
  the space around the block it stands for, where Astryx's has none. A link
  to one of its headings (`#usage`) goes there only with `headings`, and
  any other without a scheme (`/docs`) opens nothing unless
  `on_link_click` handles it. A double click selects a run of letters, digits and underscores, where Chrome knows the
  words of languages written without spaces. While streaming, all of the
  text shown so far is read again for each new part, where Astryx keeps the
  blocks that are complete (see [Performance](performance.md)). A theme's
  own rules for its parts (no bundled theme has any) are not read. As with
  `Avatar`, parity does not compare image pixels.
- `MediaTheme`'s `auto` mode takes its `fallback` side: Astryx measures
  the surface painted behind it, which GPUI cannot read. `fallback` has
  no parity case for that reason.
- `MetadataList` sizes its label column from the labels and icons
  measured on the frame before, like `FormLayout`: the first frame lays
  each label out at its own width. GPUI has no baseline alignment, so a
  label and its value are lined up from the font's metrics, as Chrome's
  grid places them. The Show more toggle draws Astryx's focus ring where
  Chrome draws its default focus outline with the same values.
- `MobileNav` keeps no room for a device's safe area. With the `Auto` side it
  opens from the half of the window its opener was pressed in, which only an
  `AppShell`'s `MobileNavToggle` records; another opener counts as the
  pointer's position, and one used from the keyboard as the end edge.
- `MoreMenu` takes `DropdownMenu` rows rather than Astryx's `items` data
  array, and has no `presentation` (see `DropdownMenu`).
- `MultiSelector` has no bottom-sheet presentation (`presentation`) and no
  row actions (an option's `action`, which turns the list into a grid).
  `render_trigger` hands your control whether the list is open rather than
  props to spread on it, so screen readers hear a plain button; the open
  list takes focus from it. `open` and `on_open_change` stand in for
  `handleRef`. `changeAction`,
  `htmlName` and `InputGroup` integration are not ported.
  With `has_search`, Astryx's popup
  is never narrower than the browser's default text input; here it follows
  the trigger's width, so parity cases with a search use a trigger wide
  enough for both. The same goes for `Selector`.
- `NumberInput` posts no form value (`htmlName`, `autoComplete`), takes no
  `onKeyDown`, tells screen readers the number in the text it shows (so a
  draft before it commits, and none for formatted text, where Astryx tells
  the committed value: GPUI Kit's spin button reads it itself), and shows its steppers on every pointer, where Astryx hides
  them for coarse (touch) pointers. Parity covers it at rest, hovered,
  focused and with a stepper hovered or pressed; typed drafts, rejections,
  stepping and held steppers are covered by headless tests.
- `Outline` has no DOM to find headings by id: a `Markdown` tells where its
  own are (`headings`), and for others each item names its heading's child
  index in the scroll container (`OutlineItem::target`), whose
  `ScrollHandle` the app passes; there is no nearest scrollable ancestor to
  find. Astryx's `href` hash and its `linkComponent` have no GPUI
  counterpart. Following a link leaves keyboard focus on it: Astryx moves it
  into the section, where a heading here is nothing that takes focus. Each
  link is one line, so the active bar is placed from its index rather than
  anchored to the link (CSS anchor positioning).
- `Carousel` has no iOS paging (`hasSnap` with a `useSnapPaging()` value):
  with `has_snap` it rests on an item, as `hasSnap` alone does. GPUI has no
  masks, so its faded edges are painted over the items in what lies behind
  the carousel, and an image or a gradient there shows as a band of its
  nearest flat color. Its buttons are drawn in the carousel rather than above
  the window's content, so a parent that clips cuts their shadows.
- `OverflowList` always folds to its own width: Astryx's
  `behavior="observeParent"`, which counts its parent's, is not ported. It
  keeps its items whole where Astryx's may cut their labels: Astryx makes
  room for an indicator that counts every item ("+4") and shrinks the items
  by the difference if the one it draws ("+2") is wider, by 0.16px in
  gothic's Fustat. `on_overflow_change` knows items by their place, not by
  a key, so it stays silent when one folded item takes another's place.
- `Overlay` cannot read its media's corner radius as Astryx's does; set
  it with `radius`. Its scrim does not fade in when it first shows
  (Astryx's `@starting-style`), and does not take the pointer from the
  media under it. There is no tap to toggle on touch screens. The parity
  cases show the hover reveal only as hidden: parity's headless Chrome
  reports a pointer that cannot hover, where Astryx's hover mode becomes
  tap to toggle.
- `Pagination` is controlled with no optimistic page: `on_change` reports
  the page asked for, and the caller passes it back. `changeAction` and
  page links (`getPageHref`, `as`) are not ported. Disabled controls leave the Tab
  order, as `Button` does, where Astryx keeps them focusable; that goes for
  disabled dots too. A dot changes color at once, without Astryx's fade. Parity covers the
  variants at rest and a page button hovered and pressed; clicks, steps,
  the dots' arrow keys, the page box and the page-size selector are covered
  by headless tests.
- `Popover`, `DropdownMenu`, `Selector` and `MultiSelector` place their layer as Astryx's
  layer runtime does: flipped, then slid along the trigger, when it does not
  fit, kept `--spacing-4` from the window edges and capped to the window.
  GPUI reports a layer's size only once it is painted, so a layer that must
  move lands in its place one frame after it opens, while it is still
  fading in. Next to the window's edge a browser first narrows a panel
  whose text can wrap (to 84 pixels, for a trigger 100 from the edge), and
  so does it a `Tooltip` or `HoverCard`; here they keep their width and move
  over. `Popover` fades and slides in as Astryx's does, but does not
  grow from 95% (GPUI cannot scale an element). There is no bottom-sheet
  presentation and no separate anchor (`anchorRef`). GPUI Kit's popover
  gives its content the dialog role itself and takes no label for it, so
  `label` and `role` are not ported, and GPUI's accessibility tree has no
  modal marker (`isModal`). Escape always
  closes it (`hasEscapeDismiss`), opening always moves focus into it
  (`hasAutoFocus`), and `isEnabled` is not ported.
- `ProgressBar` marks keep Astryx's default 2 by 8 pixel tick: no bundled
  theme sizes the `progress-bar-mark` target, so none is exported to read.
  The tooltip a focused mark shows has no parity case of its own; it is
  the ported `Tooltip`, which has its own.
- A disabled `RadioList`'s options leave the tab order, where Astryx keeps
  them focusable while the group has a disabled message: GPUI Kit's radios
  take disabled options out. The message therefore shows on hover only.
  With nothing chosen, Shift+Tab enters the list at its first option, where
  Astryx's enters at its last.
  `htmlName` and the container and control style props are not ported.
- `Resizable` sizes are in pixels: percent and string sizes, a container
  to measure them against (`containerRef`), saved sizes (`autoSaveId`),
  groups of regions sharing a container (`regions`, `shrinkOrder`) and
  the legacy width options are not ported. A `LayoutPanel` slides closed
  and open as Astryx's does, but the content beside it reflows along the
  way instead of gliding, and a release has no velocity and settles on a
  snap point at once. A pane of your own sized by `size` changes at once.
  The handle does not build on gpui-base's `resize_handle`, whose grab band is
  a fixed 9px: Astryx's is `--spacing-4` wide, capped by the pane, and its
  pill grabs too.
- Scrollbars are GPUI Kit's, drawn over the content, where Astryx shows the
  platform's native ones: they take no room of their own, so where a
  browser's would (Linux, Windows) the content is wider here. They show
  while a container scrolls, and always when macOS or Windows is set to
  always show them; GPUI reads no such setting on Linux. Parity hides them
  on both sides, so only UI tests check them. An app gives its own
  containers one with `ContainScroll::show_scrollbar`.
- `ScrollableArea`'s `overscroll` setting is not ported, nor
  `stickyContainment`, which only matters to a Sticky (not ported either).
- `Section` takes pixel sizes (GPUI lengths through `Styled`) where
  Astryx also takes CSS strings, and has no `as` or `xstyle`.
- A disabled `SegmentedControl` leaves the tab order, where Astryx web keeps
  its selected segment focusable with `aria-disabled`: GPUI Kit's radio
  takes a disabled radio out of the tab order itself. Its disabled message
  therefore shows on hover only. For the same reason Tab enters an enabled
  control whose selected segment is disabled on its first enabled segment.
  The selection slides for pointer and keyboard changes. A press that slides
  picks the segment it ends on, but not from outside the control, where
  Astryx goes by the horizontal position alone; the lens does not follow the
  drag, and touch drags and their spring are not ported.
- `SelectableCard` tells a nested control's click from the surface's as
  `ClickableCard` does, and like it has no tint fade and no touch press.
- `SelectableCardGroup` takes no part in form submission (`htmlName`).
- `Selector`'s popup defaults to below the trigger rather than overlaying
  the selected option over it, and has no bottom-sheet presentation
  (`presentation`). `changeAction`, `htmlName` and `InputGroup`
  integration are not ported, and `start_icon` and an
  option's `icon` take an element rather than a semantic icon name. An
  element can be drawn once, so while the list is open the selected
  option's icon shows in its row and not in the trigger, where Astryx
  shows it in both; `render_value` draws it in both.
- `SideNav` slides to its new width as Astryx's does, but shows what it
  holds at that width from the start, where Astryx fades the labels and the
  rail's icons into each other, and the content beside it reflows along the
  way instead of gliding. A `SideNavItem` is named by its label alone, without its end content; with
  nested items, its icon in the collapsed rail shows no label tooltip on
  keyboard focus. The
  menu of a collapsed `SideNavHeading` repeats its icon only where that is an
  `Icon`: GPUI draws any other element once. When the
  nav collapses over the control with focus, focus goes to the collapse
  button, or without one to the rail's first control, where Astryx looks for
  the nearest row the rail keeps.
- `Slider`'s thumb follows the mouse from its first movement and stays
  under it. Astryx tracks a thumb as iOS does: it starts 10 pixels late and
  falls a little behind on a long drag. A finger's drag comes from GPUI
  Kit: the thumb centers under the finger and does not coast.
- `Stepper` takes each `Step`'s index from its position (no `step`
  prop).
- A disabled `Switch` leaves the tab order, where Astryx web keeps it
  focusable with `aria-disabled`: GPUI Kit's switch takes a disabled switch
  out of the tab order itself. Its disabled message therefore shows on hover
  only. The message centers on the switch's row, where Astryx anchors it on
  the switch (`Tooltip` has no separate anchor). `changeAction` and its
  optimistic value and `htmlName` are not ported, and `label_icon` takes an
  element rather than a semantic icon name. The touch presentation (a thumb that lifts and follows the finger)
  is not ported.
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
  span columns. Incremental loading (`useTableInfiniteScroll`) leaves
  the request to the caller: `loading_more` says one is under way. The end
  of the rows coming into view asks once per number of rows, so a batch
  that fails or adds nothing waits for the button, where Astryx pauses when
  the caller's promise rejects. The boundary
  hints still take coarse pointers, and a focused separator shows its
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
  Every divider is centered on the line Chrome centers it on, though it is
  the bottom or right border of the cell before it. A row's fill stops at
  the dividers around its cells, as Chrome paints it, and a group
  heading's reaches under half of each; a background set on a `TableRow`
  itself lies under its own bottom divider instead.
  Children-mode tables approximate CSS `table-layout: auto` by measuring
  shaped text widths. A cell that spans columns shares its width among
  them in the order the rows come, where Chrome first settles the columns
  from the cells that span one.
- `TabList` paints its scrolled edges' fades over the tabs in what lies
  behind the list, since GPUI has no masks: over a backdrop that is not one
  flat color (an image, a gradient) the fade shows as a band of the
  nearest flat color. Link tabs (`href`) and the navigation pattern
  (`role="navigation"`) are not ported: gpui-base's `Tab` sets its
  accessibility role itself, after the caller's, so a tab cannot become a
  link. The panel link (`panelId`) is not ported either. A tab is disabled with
  `Tab::disabled`, which Astryx web has only as `aria-disabled`.
- `TextArea` has the same gaps as `TextInput`. Its resize grip has no
  keyboard or accessibility counterpart (neither has Chrome's), and the
  height it sets is kept per field for as long as the field is shown, not
  reported. A word that fills a line exactly,
  followed by a space, wraps to the next line in GPUI, where CSS lets the
  space hang past the edge. `on_paste` reports the pasted text but cannot
  stop the paste. `htmlMaxLength` is not ported: GPUI Kit's multi-line
  state has no length cap or edit validator, and refusing an edit after the
  fact would move the caret.
- Fields you type in (`TextInput`, `TextArea`, `NumberInput`, the date and
  time fields, `Typeahead`, `Tokenizer`) hand their description, status
  message, disabled message and states (required, invalid, busy, disabled)
  to screen readers on a group around the text, not on the text itself as
  Astryx does: GPUI Kit's editor builds its own accessibility node and takes
  none of them for it. The texts are the group's name, "Required" first,
  which screen readers are expected to say as focus enters the field; none
  has been tried.
- `TextInput`'s and `TextArea`'s `loading` spinner shows for the caller's
  flag only: Astryx also shows it while a `changeAction` is under way, which
  is not ported. Parity covers the disabled message at rest; its tooltip is
  covered by headless tests. `TextInput` passes `enterKeyHint`,
  `autoCapitalize` and `hasAutoCorrect` to a touch keyboard, but GPUI
  asks for no keyboard layout (`inputMode`), knows no autofill
  (`autoComplete`), and ties spellcheck to autocorrect (`hasSpellCheck`).
  Unset, GPUI Kit turns capitalization and autocorrect off, where a browser
  keeps its own defaults.
- `Thumbnail` draws its image with GPUI's image element, as `Avatar`; parity
  does not compare image pixels, so its cases cover an image that fails to
  load (the placeholder) and the parts drawn over one. Under a coarse pointer
  Astryx keeps the remove button shown, widens its hit area by 2px and
  drops the press tint; GPUI reports no pointer type, so none of this is
  ported.
- `TimeInput` is Astryx's typed field only: the bottom sheet with time
  wheels and the browser's own time field, which Astryx shows on touch
  screens or for some `presentation`s, are not ported. Its rules for typed
  times are tested against Astryx's parser in all of its locales. It takes
  no `changeAction` and whole minutes for `increment`, and
  without a width the field is as wide as its container gives it, at least
  120px, where Chrome makes room for 20 characters.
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
  Astryx's focus ring rather than Chrome's default outline. Its card case
  puts the copy button on the row with the widest label, since the
  comparator credits GPUI's text rounding per row, not per grid column.
- `Toast` has no swipe to dismiss (Astryx's is for a finger or a pen, not
  a mouse), and its viewport draws above everything, dialogs included, rather than moving
  into the topmost modal outlet. A `Toast` drawn on its own sits at rest:
  only toasts shown through `show_toast` in a `ToastViewport` fade and
  slide in and out, where Astryx animates any card's first render. Those
  alone are read out, by their text: a body built from other elements is
  not. `isExiting` is the viewport's to set.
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
- `Token` has no tint fade and no touch press, as `ClickableCard`. It
  takes no names from PowerSearch (Astryx's `TokenNamingContext`), and
  a link token with a remove button has no Cmd/Ctrl-click to open in a new
  tab.
- `Toolbar` is one Tab stop as in Astryx, but from a control that uses the
  arrow keys itself (a text field, a slider, a segmented control, a
  `ButtonGroup`) Tab goes on to the toolbar's next control rather than
  leaving it: the arrow keys never bring focus out of these here. Its
  "← → to navigate" hint shows on the library's buttons and avatars only,
  which note where they are. It does not watch its lanes wrap to move a
  bottom divider onto a tab list's indicator.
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
  pattern and antialiasing on Linux.
  Whether it fits on a side leaves out its gap to the trigger
  (`--spacing-1`), which gpui-base does not count: with room for the
  tooltip but not the gap, it stays closer to the trigger where Astryx's
  flips.
- `TopNav`'s links open with the platform, so `target`,
  `rel`, `download` and `as` are not ported. A pointer that rests exactly
  where it left the heading closes the menu, where Astryx's stays open. Tab
  past its last control goes to the window's first tab stop, as GPUI draws
  the menu last, where a browser goes on from the heading. The heading's
  links and menu buttons draw Astryx's focus ring where Chrome draws its
  default outline.
- Picking an item of a `NavHeadingMenu` closes the menu in every heading.
  Astryx's stays open in an expanded `SideNavHeading`, on purpose; ours
  does with `close_on_select(false)` on the item. A label and a description
  are text, not elements, and a press held on one item and released on
  another picks neither.
- `TopNavMenu` and `TopNavMegaMenu` share the pointer and Tab gaps of a
  `TopNavHeading`'s menu, above. Their links open with the platform, so
  `as` is not ported. A press held on one item and released on another
  picks neither, and a pick with a pen counts as one with the mouse, which
  leaves the menu open. With an app's own elements among its items, the
  columns of a mega menu stay as wide as each other, and can get narrower
  than their longest word: GPUI's smallest width for a text is that of its
  whole line. In a right-to-left layout, a featured card's arrow is "←"
  where Astryx mirrors "→", and Chrome draws that arrow half a device pixel
  higher at some positions.
- `TreeList`'s links open
  with the platform, so `target` is not ported. A label is text, not an
  element. Enter and Space on a row run its own link or click handler;
  Astryx also presses the first button in a row that has neither, where here
  Tab reaches that button. A disabled row's start and end content fade layer
  by layer, as GPUI has no group opacity: white text on a solid `Badge`
  there reads fainter than Astryx's. Rows are siblings in the
  accessibility tree, placed by their level and position rather than nested
  in groups.
- `Typeahead` announces the highlighted result as keys move to it, where
  Astryx points its input at it, and shares `TextInput`'s description gap.
  `autofocus` on a field that starts with a value focuses the value,
  where Astryx focuses the text input hidden behind it, which shows no
  focus. A popup of your own (`menu`), the `handleRef` that opens and closes
  it, answers a search gives in parts (`context.update`) and `onKeyDown`
  are not ported. A search's task has no error to report, so one that fails
  answers with an empty list.
- `Tokenizer` shares `Typeahead`'s gaps in what it announces, in searches and
  in `menu`, `handleRef` and `onKeyDown`. Right to left, its expanded layer
  (`unfocusedLayer`) opens over the field; Astryx's opens beside it, as its
  `left` does not mirror yet (its own note). It posts no form value (`htmlName`),
  and its `presentation` in a bottom sheet, which Astryx has for touch
  screens, is not ported. In an
  `InputGroup` its line of tokens fades at the ends as Astryx's does, painted
  over in the field's background color, which a background of your own under
  a translucent one would not match. A disabled one that overflows there is
  not a tab stop of its own, where Astryx lets the keyboard scroll it; the
  pointer does.
- `TransferList` takes its option's `description` and its `empty_search_text`
  as text, not elements. Its reorder handles always show, at the rows' end:
  `Reorderable` has no `handle.placement` and no `revealBehavior`. A disabled
  list's buttons leave the tab order, where Astryx web keeps them reachable.
  Each list keeps 15 pixels for its scrollbar, as Chrome does on Linux and
  Windows; on macOS, where scrollbars lie over the page, Chrome keeps none.
- `TransferListSelector` has no `changeAction`: set `loading` while a change
  is saved. Its `trigger_label` is text, not an element, and its `width` is in
  pixels, where Astryx also takes a CSS length. While it loads, its list keeps
  the arrow: GPUI has no `progress` cursor.
- `PowerSearch` always edits in a popover: Astryx's bottom sheet for small
  screens (`presentation`) is not ported. Nor are its `components`
  overrides (`PowerSearchInput::Custom` and `entities_drawn` draw an input
  and an item of your own), icons on the options of an enum, presets for a
  date range, and the `applyFilters` helper that runs filters over an
  array: an app matches its own data. Entities come from a source rather
  than as any text. A group can hold a filter whose operator takes no value
  ("is true"), which Astryx never counts complete, so that its Apply button
  stays disabled. Focus follows the desktop: a press that
  opens the editor shows no focus ring, where Chrome shows one in a text
  field, and a date range opens on the day the arrow keys start from, where
  Astryx focuses a button of its calendar that Tab does not reach. Parity
  opens those editors from the keyboard.
- `Lightbox` plays no video, as GPUI has no player: `LightboxMedia::content`
  shows one of your own, and `hasAutoPlay` has nothing to start. A caption is
  plain text. What is behind the viewer is dimmed but not blurred, and GPUI
  has no zoom-in cursor, so a photo that zooms keeps the arrow. The gestures
  of a touch screen (a swipe to the next photo, a drag down to close, a pan
  that coasts) are not ported.
- `FileInput` holds paths, where a browser holds the files themselves. The
  system's dialog lists every file, as GPUI's gives it no filter: `accept` is
  checked on what it returns. A file's MIME type comes from its extension,
  as in a browser, but by a table of common ones, not the system's. It posts
  no form value (`htmlName`), has no `changeAction`, and a pick that holds
  too many files for a field of one keeps, and announces, the first.
  Disabled with an attached status, its lower half lies faded over the
  status's color and its upper half over the page's. GPUI has no group
  opacity, and the color that stands for it counts on one backdrop, the
  page's, so what is drawn in the lower half differs under a strong status
  color, as Butter's, Gothic's or y2k's (listed in
  `parity/expected-failures.json`).
