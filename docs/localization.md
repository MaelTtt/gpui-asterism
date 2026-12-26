# Localization

Built-in text, such as a banner's Expand and Dismiss, a field's Optional
marker, a key's Ctrl and a text area's counter, uses Astryx's message keys
and catalogs, exported from Astryx's `locales` with the tokens: its English,
its 30 translations and its `pseudo` locale. Set the locale with a BCP 47
tag; plural categories and numbers follow it:

```rust
gpui_asterism::i18n::set_locale(cx, "fr-FR");
```

A tag finds its catalog as Astryx's `resolveLocaleChain` does (`fr-CA` falls
back to `fr-FR`, `pt` to `pt-BR`), and a message a catalog leaves out shows
in English. An app can still answer the keys it wants worded its own way;
its translator comes before the bundled catalogs:

```rust
gpui_asterism::i18n::set_translator(cx, |message, _| match message.key {
    "@astryx.banner.expand" => Some(message.format("Déplier")),
    _ => None,
});
```

The buttons of `TitleBar`, which Astryx does not have, and the menu a
right-click on a field's text, selected text or a link opens, which it leaves
to the browser, are in English only. Their keys, for a translator to answer, are
`@asterism.titleBar.minimize`, `@asterism.titleBar.maximize`,
`@asterism.titleBar.restore` and `@asterism.titleBar.close`;
`@asterism.textMenu.cut`, `@asterism.textMenu.copy`,
`@asterism.textMenu.paste` and `@asterism.textMenu.selectAll`.

A message's `args` hold the values its pattern names, `message.locale` the
locale, `message.pattern()` Astryx's ICU MessageFormat pattern for it, and
`message.format` formats a pattern of the app's own with the locale's rules.
`cargo run -- --locale ja-JP` and `cargo xtask shot --locale ja-JP` show the
gallery in a locale.

Dates and times (`Calendar`, `DateInput`, `DateRangeInput`, `DateTimeInput`,
`TimeInput`, `Timestamp`) are written with the date, time and zone patterns
Chrome's `Intl` uses for each of Astryx's locales, exported with the tokens
and formatted with ICU4X; relative phrases ("2 hours ago") come from the same
export. `DateInput` reads typed dates with each locale's words and field
order, exported from Astryx's own parser, and `TimeInput` typed times with its
separators and words for morning and afternoon; `DateTimeInput` reads both.

These components and `Timer` read the current time from
`gpui_asterism::clock::now`, which an app or test can pin:

```rust
gpui_asterism::clock::set_now(cx, Some(std::time::SystemTime::UNIX_EPOCH));
```
