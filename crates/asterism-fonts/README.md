# asterism-fonts

The fonts [Astryx](https://astryx.atmeta.com)'s themes name, as static
TrueType files a native app can load. An unofficial companion of
[gpui-asterism](https://github.com/maelttt/gpui-asterism), which loads the
ones its theme draws with by itself. Not affiliated with or endorsed by Meta.

| Theme | Text | Headings | Code | Display |
| --- | --- | --- | --- | --- |
| neutral | Figtree | Figtree | the system's | |
| butter | Outfit | Outfit | JetBrains Mono | Sarina |
| chocolate | Albert Sans | Fraunces | JetBrains Mono | |
| gothic | Fustat | Fustat | JetBrains Mono | Manufacturing Consent, UnifrakturMaguntia |
| matcha | DM Sans | Playwrite US Trad | JetBrains Mono | |
| stone | Figtree | Montserrat | JetBrains Mono | |
| y2k | Poppins | Poppins | JetBrains Mono | Crimson Text |

```rust
let figtree = asterism_fonts::family("Figtree").unwrap();
// Regular, medium, semibold and bold, then their italics.
assert_eq!(figtree.files.len(), 8);
```

The files come from Google Fonts, unmodified, with three exceptions:

- Fraunces, whose letters change with their size, is cut from the variable
  font into one family for each size Astryx draws it at (`Fraunces 24pt`), and
  `Family::cut` picks the one for a size.
- Playwrite US Trad has no bold, and matcha's headings ask for one.
  `PlaywriteUSTrad-Bold.ttf` is the regular with its letters thickened the way
  Chrome does it on the web.
- The italics of the text families are the upright letters slanted the way
  Chrome does it: Astryx ships no italics, and GPUI does not slant letters
  itself. The heading, code and display families have none, so italics in
  those stay upright.

The code is MIT or Apache-2.0. Each font is under the SIL Open Font License,
in the `OFL.txt` beside it. The license lets an app embed the fonts, whatever
the app's own license; each file carries its copyright and license.
