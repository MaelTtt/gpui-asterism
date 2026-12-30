# Friction

What got in the way while building whole pages with gpui-asterism, noted as it
happened. The gallery's templates are remade from Astryx's own page templates,
which is close to building an app. An entry says what was awkward and what
would fix it, and is marked once the library changed.

| Found in | What was awkward | What would fix it | State |
| --- | --- | --- | --- |
| AI Chat | An app cannot draw an icon: the theme's icons are reachable by name only inside menus and navigation, and Astryx's `Icon` is not ported. | Port `Icon`: the theme's icons by name, an app's own from SVG bytes. | fixed |
| AI Chat | Some handlers take only `(window, cx)` (`ChatComposer::on_stop`, `CodeBlock::on_copy`), so `cx.listener` does not fit them as it fits `on_click` and `on_change`. The page has to clone its entity and call `update`. | Every handler now takes an event argument first: what it reports (the text or number on `on_enter`, the code on `on_copy`), or `&()`. | fixed |
| AI Chat | `ScrollableArea` cannot be laid out as our other containers can: it has `width` and `height`, but not `flex_1`. Filling a panel takes a `div` around it. | Implement `Styled` for it. | fixed |
| AI Chat | A document put in a `LayoutContent` that does not scroll by itself was as tall as its text, so it neither scrolled nor said why. `flex_1` does nothing there, `h_full` does. | Astryx's content is a block too, so only its documentation says so now. | fixed |
| AI Chat | Messages pass sharply behind the composer. Astryx blurs them, which GPUI cannot do. | Fade them into the page's background around the composer. | fixed |
| AI Chat | A page that paints its own background with `bg` cannot tell the components in it, which fade into the theme's body color instead (`ChatLayout`, `Carousel`, disabled controls). Only `Card`, `Section` and the like say what they paint. | `on_background(color, child)` tells them. A `Card` or `Section` given a `bg` says that color too. | fixed |
| AI Chat | Showing the document beside the chat or over it depends on the page's own width. Astryx uses a container query; here it took a `canvas` that stored its width and notified. | GPUI has `container_query`, which gives its content the size it has. The guides show it now. | fixed |
| AI Chat | Nearly every part seemed to need an id unlike all others (16 for timestamps and metadata lines alone), and a `DropdownMenu` a second one for its button. | They only need to differ within one parent, so `"time"` can repeat in every message. The guides say so now. | fixed |
| AI Chat | `padding` is a number of pixels on `Card`, `Dialog` and `Layout`, and a `SpacingStep` on `Stack` and `ScrollableArea`. | Every `padding` and `gap` takes a `SpacingStep` now, as Astryx's do. | fixed |
| AI Chat | Astryx's page has a title that only screen readers read. | Port `VisuallyHidden`. | fixed |
| AI Chat | `CodeBlock` colored only JSON and Rust, and drew tabs four columns wide. | Color every language Astryx has built in, with its two-column tabs. | fixed |
| AI Chat | Selecting text in the chat went on into the document beside it. | A selection stays in the `ChatLayout`, `LayoutContent` or `LayoutPanel` it starts in. | fixed |
| AI Chat | On Linux, scrolling with a touchpad stopped dead when the fingers lifted. | Let the content coast, as GPUI leaves it out. | fixed |
| Settings Panels | In a narrow window, the labels of `Switch` and `CheckboxInput` ran out of their row instead of wrapping. | Let them shrink, as Astryx's do. | fixed |
| Settings Panels | Rows that repeat hold a link with the same id, and a `Stack` cannot take an id to tell them apart. It took a `div` around each row. | Give `Stack` an `id`. | fixed |
| Settings Panels | A sentence with a link in it ("See details in our Privacy Policy") cannot be one `Text`, which takes only a string. In a wrapping `HStack`, the words before the link go to a line of their own. | `Text` takes links among its words (`Text::new("See our ").link(…).text(".")`). | fixed |
| Kanban Board | A `Toolbar` in a `LayoutHeader`, or a `Section` in a `Stack`, did not reach the edges it should, so the header was 80 px tall instead of 48. | Tell a container's children which of them is first and last. | fixed |
| Kanban Board | A `Heading` was announced at the level it looks like, so small card titles broke the page's outline. | Port `accessibilityLevel`. | fixed |
| Kanban Board | The theme's shadows could be read but not named by an app, so a carried card could not take one. | Export `shadows`. | fixed |
| Kanban Board | Dropping a card between two others takes knowing where each card is, and GPUI tells a drop only the pointer's place. The page notes the bounds of every card and column with a `canvas` in each. | Astryx has no component for it either, and its page also measures its cards by hand, so it stays with the app. | by design |
| File Explorer | A `SegmentedControl` in a small `Toolbar` stayed medium, unlike the buttons beside it. So did a `Selector`, a `MultiSelector` and a `TabList`. | Let them take the size around them, as Astryx's do. | fixed |
| File Explorer | A folder opened past the window's edge stays out of sight: a scrolling `Stack` cannot be told where to scroll. Astryx's page leaves it out of sight too. | `Stack` and `StackItem` take a `ScrollHandle` (`scroll_handle`); our page brings what opens into view. | fixed |
| Login Split | A page title in a display `Text` was not announced as a heading, and a display `Heading` is heavier. | `Text` takes a heading level (`heading`), as Astryx's `as="h1"`. | fixed |
| Login Card | An `Icon` draws in one color, so Google's mark took a GPUI `img` of the SVG in a box of its own size. | Astryx's page writes the mark's SVG by hand too, so it stays with the app. | by design |
| Contact Form | The goals are `Token`s a click turns blue, so only their color says which are chosen: a `Token` cannot be announced as pressed. | Astryx's cannot either; a `ToggleButton` can, and looks different. | by design |
| A coding agent's app | Sending a message while scrolled up could not take the conversation to it, and following could not be turned off. | `ChatScrollHandle` and `ChatLayout::auto_follow`. | fixed |
| A coding agent's app | Enter in a `CommandPalette` does nothing until an arrow key picks a command. | Astryx's does the same; `highlight_first` picks the first result. | fixed |
| A coding agent's app | A field's `width` took only pixels, so filling a row took a wrapper. | Fields take any length. | fixed |
| A coding agent's app | A shortcut handled by a view did nothing until something in it was clicked. | The view has to take focus as its window opens. The guides say so now, and the desktop example does it. | fixed |
| A coding agent's app | A diff has one column of line numbers, not the old and the new. | Astryx's `CodeBlock` has one too, so a diff view stays with the app. | by design |
