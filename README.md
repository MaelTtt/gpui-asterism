<img src="https://raw.githubusercontent.com/MaelTtt/gpui-asterism/main/docs/logo.svg" width="112" height="112" alt="Three white asterisks at the corners of a triangle">

# gpui-asterism

A Rust UI component library for native desktop apps, built on
[GPUI](https://gpui.rs). It ports [Astryx](https://github.com/meta/astryx),
Meta's open source design system, with no webview and no HTML. An asterism is
a pattern of stars, and the typographic mark ⁂.

> Unofficial. Not affiliated with, sponsored by or endorsed by Meta. Astryx is
> MIT licensed by Meta Platforms, Inc.; see
> [NOTICE](https://github.com/MaelTtt/gpui-asterism/blob/main/NOTICE).

![Gallery previews of Badge, Banner, Token, ButtonGroup, SegmentedControl, AlertDialog, FieldStatus, Kbd and Collapsible](https://raw.githubusercontent.com/MaelTtt/gpui-asterism/main/docs/components-light.png)

- **173 of Astryx's 214 components**, from buttons and form fields to tables,
  calendars, dialogs, menus and a command palette.
- **8 themes, light and dark**, and [your own](https://github.com/MaelTtt/gpui-asterism/blob/main/docs/theming.md),
  made in the gallery, at runtime or from an Astryx `defineTheme`.
- **Checked against the original**: a
  [parity tool](https://github.com/MaelTtt/gpui-asterism/blob/main/parity/README.md)
  draws each component with Astryx web and with GPUI, in every theme, and
  compares what they paint.
- **Keyboard, focus and screen reader support** in the components, and their
  built-in text in Astryx's 30 translations.
- **Linux, macOS and Windows**, all tested in CI.

![Gallery previews of Toast, Drawer, Spinner, DropdownMenu, CommentPin and Popover in dark mode](https://raw.githubusercontent.com/MaelTtt/gpui-asterism/main/docs/components-dark.png)

## Usage

```toml
[dependencies]
gpui-asterism = { git = "https://github.com/MaelTtt/gpui-asterism" }
```

```rust,no_run
use gpui_asterism::*;

struct Hello;

impl Render for Hello {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .asterism_page(cx)
            .flex()
            .flex_col()
            .items_start()
            .p_4()
            .gap_2()
            .child(Heading::new(1, "Hello"))
            .child(Button::new("go", "Let's go").variant(ButtonVariant::Primary))
    }
}

fn main() {
    gpui_asterism::application().run(|cx| {
        gpui_asterism::init(cx);
        gpui_asterism::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Hello))
            .detach_and_log_err(cx);
    });
}
```

`gpui-asterism` is the only dependency an app needs: it re-exports GPUI through
[GPUI Kit](https://gpui-kit.com), which pins a matching GPUI release. On
Linux, first install the build dependencies listed in the
[CI workflow](https://github.com/MaelTtt/gpui-asterism/blob/main/.github/workflows/ci.yml).

Colors, spacing and type come from the theme, which follows the system's light
or dark mode until you set one:

```rust,ignore
use gpui_asterism::{Theme, tokens::{Mode, themes}};

Theme::set_theme(&themes::NEUTRAL, cx);
Theme::set_mode(Mode::Dark, cx);
let accent = cx.tokens().color.accent;
```

## Gallery

The gallery shows every component live with its usage, a few full-page
templates, and a page to make a theme:

```sh
git clone https://github.com/MaelTtt/gpui-asterism
cd gpui-asterism
cargo run
```

Open it on a theme or a page with, for example,
`cargo run -- --theme matcha --mode dark --page components/Button`.

## Components

| | |
| --- | --- |
| Actions | `Button`, `ButtonGroup`, `IconButton`, `Link`, `MoreMenu`, `ToggleButton`, `Toolbar` |
| Text | `Blockquote`, `Citation`, `Code`, `CodeBlock`, `Heading`, `Kbd`, `Markdown`, `Text`, `VisuallyHidden` |
| Chat | `ChatComposer`, `ChatComposerDrawer`, `ChatComposerInput`, `ChatLayout`, `ChatLayoutScrollButton`, `ChatMessage`, `ChatMessageBubble`, `ChatMessageList`, `ChatMessageMetadata`, `ChatSendButton`, `ChatSystemMessage`, `ChatTokenizedText`, `ChatToolCalls` |
| Fields | `Checkbox`, `CheckboxList`, `ComplexSelector`, `FileInput`, `FormLayout`, `InputGroup`, `MultiSelector`, `NumberInput`, `PowerSearch`, `RadioList`, `SegmentedControl`, `Selector`, `Slider`, `Switch`, `TextArea`, `TextInput`, `Tokenizer`, `TransferList`, `TransferListSelector`, `Typeahead` |
| Dates and times | `Calendar`, `DateInput`, `DateRangeInput`, `DateTimeInput`, `TimeInput`, `Timer`, `Timestamp` |
| Data | `List`, `MetadataList`, `Pagination`, `Table`, `TreeList` |
| Navigation | `Breadcrumbs`, `MobileNav`, `NavHeadingMenu`, `NavIcon`, `Outline`, `SideNav`, `Stepper`, `TabList`, `TopNav`, `TopNavMegaMenu`, `TopNavMenu` |
| Overlays | `AlertDialog`, `BottomSheet`, `CommandPalette`, `ContextMenu`, `Dialog`, `Drawer`, `DropdownMenu`, `HoverCard`, `InfoTip`, `Popover`, `Tooltip` |
| Status | `Badge`, `Banner`, `EmptyState`, `FieldStatus`, `ProgressBar`, `Skeleton`, `Spinner`, `StatusDot`, `Toast`, `Token` |
| Media and people | `AspectRatio`, `Avatar`, `AvatarGroup`, `CommentPin`, `Icon`, `Lightbox`, `MediaTheme`, `Overlay`, `Thumbnail` |
| Layout | `AppShell`, `Card`, `Carousel`, `Center`, `ClickableCard`, `Collapsible`, `Divider`, `Grid`, `Layout`, `OverflowList`, `Resizable`, `ScrollableArea`, `Section`, `SelectableCard`, `Stack` |
| Extras (not in Astryx) | `MenuBar`, `TitleBar` |

The extras are the two visual parts a native window needs and a web page does
not. The rest of an app (settings, updates, installers, remembering where a
window was) is left to the app. `cargo run -p gpui-asterism --example desktop`
is a small one.

What GPUI cannot draw yet, or a port leaves out, is written down in
[Known gaps](https://github.com/MaelTtt/gpui-asterism/blob/main/docs/known-gaps.md).

## Documentation

- [Guides](https://github.com/MaelTtt/gpui-asterism/blob/main/docs/guides.md):
  how to lay out an app, check a form, load data, filter a table, test a view
- [Components](https://github.com/MaelTtt/gpui-asterism/blob/main/docs/components.md):
  the options of each one
- [Theming](https://github.com/MaelTtt/gpui-asterism/blob/main/docs/theming.md):
  bundled themes, your own, component styles and fonts
- [Localization](https://github.com/MaelTtt/gpui-asterism/blob/main/docs/localization.md):
  locales, your own wording, dates and times
- [Performance](https://github.com/MaelTtt/gpui-asterism/blob/main/docs/performance.md):
  frame times, long lists and smooth debug builds
- [Known gaps](https://github.com/MaelTtt/gpui-asterism/blob/main/docs/known-gaps.md)
  and [coverage](https://github.com/MaelTtt/gpui-asterism/blob/main/docs/coverage.md),
  prop by prop
- [Contributing](https://github.com/MaelTtt/gpui-asterism/blob/main/CONTRIBUTING.md):
  the repository's layout, its checks and updating Astryx

The tokens are also a crate of their own,
[`asterism-tokens`](https://github.com/MaelTtt/gpui-asterism/tree/main/crates/asterism-tokens):
typed `no_std` constants without GPUI.

## License

Licensed under either of
[Apache License, Version 2.0](https://github.com/MaelTtt/gpui-asterism/blob/main/LICENSE-APACHE)
or [MIT license](https://github.com/MaelTtt/gpui-asterism/blob/main/LICENSE-MIT)
at your option. Material from Astryx (MIT, © Meta Platforms, Inc.) and the
icon and date data of other projects keep their own licenses; see
[NOTICE](https://github.com/MaelTtt/gpui-asterism/blob/main/NOTICE).
