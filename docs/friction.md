# Friction

What got in the way while building whole pages with gpui-asterism, noted as it
happened. The gallery's templates are remade from Astryx's own page templates,
which is close to building an app. An entry says what was awkward and what
would fix it, and is marked once the library changed.

| Found in | What was awkward | What would fix it | State |
| --- | --- | --- | --- |
| AI Chat | An app cannot draw an icon: the theme's icons are reachable by name only inside menus and navigation, and Astryx's `Icon` is not ported. | Port `Icon`: the theme's icons by name, an app's own from SVG bytes. | fixed |
| AI Chat | Some handlers take only `(window, cx)` (`ChatComposer::on_stop`, `CodeBlock::on_copy`), so `cx.listener` does not fit them as it fits `on_click` and `on_change`. The page has to clone its entity and call `update`. | Give every handler an event argument first. It changes the API, so before a release. | open |
