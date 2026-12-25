# Friction

What got in the way while building whole pages with gpui-asterism, noted as it
happened. The gallery's templates are remade from Astryx's own page templates,
which is close to building an app. An entry says what was awkward and what
would fix it, and is marked once the library changed.

| Found in | What was awkward | What would fix it | State |
| --- | --- | --- | --- |
| AI Chat | An app cannot draw an icon: the theme's icons are reachable by name only inside menus and navigation, and Astryx's `Icon` is not ported. | Port `Icon`: the theme's icons by name, an app's own from SVG bytes. | fixed |
| AI Chat | Some handlers take only `(window, cx)` (`ChatComposer::on_stop`, `CodeBlock::on_copy`), so `cx.listener` does not fit them as it fits `on_click` and `on_change`. The page has to clone its entity and call `update`. | Give every handler an event argument first. It changes the API, so before a release. | open |
| AI Chat | `ScrollableArea` cannot be laid out as our other containers can: it has `width` and `height`, but not `flex_1`. Filling a panel takes a `div` around it. | Implement `Styled` for it. | fixed |
| AI Chat | A document put in a `LayoutContent` that does not scroll by itself was as tall as its text, so it neither scrolled nor said why. `flex_1` does nothing there, `h_full` does. | Astryx's content is a block too, so only its documentation says so now. | fixed |
| AI Chat | Messages pass sharply behind the composer. Astryx blurs them, which GPUI cannot do. | Fade them into the page's background around the composer. | fixed |
| AI Chat | A page that paints its own background with `bg` cannot tell the components in it, which fade into the theme's body color instead (`ChatLayout`, `Carousel`, disabled controls). Only `Card`, `Section` and the like say what they paint. | Paint it with a `Section`, or make the way they do it public. | open |
| AI Chat | Showing the document beside the chat or over it depends on the page's own width. Astryx uses a container query; here it takes a `canvas` that stores its width and notifies. | A component that gives its content the width it has. | open |
| AI Chat | Nearly every part needs an id of its own (16 timestamps and metadata lines alone), and a `DropdownMenu` needs a second one for its button. A part's id cannot be made from its parent's in one step: `("chat", "avatar")` is not an id. | Take the id from the parent where a part appears once in it, starting with `ChatMessageMetadata` and the menu's button. | open |
| AI Chat | `padding` is a number of pixels on `Card`, `Dialog` and `Layout`, and a `SpacingStep` on `Stack` and `ScrollableArea`. | Take a `SpacingStep` everywhere. It changes the API, so before a release. | open |
| AI Chat | Astryx's page has a title that only screen readers read. | Port `VisuallyHidden`. | open |
