//! Text, code, Markdown and links.

use gpui_asterism::*;

use crate::{Gallery, row};

/// The Markdown example's source.
const MARKDOWN_CUSTOM: &str = "\
An app can draw some of it: math such as $a^2 + b^2 = c^2$ in a line, or a \
block in a language of its own.

```progress
Tests: 80
Docs: 45
```

Text goes on after it.";

/// The time and the level that start each line of a log.
fn log_tokens(code: &str) -> Vec<(std::ops::Range<usize>, CodeTokenKind)> {
    let mut tokens = Vec::new();
    let mut start = 0;
    for line in code.split('\n') {
        let mut at = start;
        for (ix, word) in line.split(' ').take(2).enumerate() {
            let kind = match word {
                _ if ix == 0 => CodeTokenKind::Comment,
                "ERROR" => CodeTokenKind::Keyword,
                "WARN" => CodeTokenKind::Number,
                _ => CodeTokenKind::String,
            };
            tokens.push((at..at + word.len(), kind));
            at += word.len() + 1;
        }
        start += line.len() + 1;
    }
    tokens
}

const OUTLINE_DOCUMENT: &str = "\
## Introduction

This article is Markdown, and the outline beside it is read from its \
headings. It marks the last heading to reach the top.

## Installation

Add the library to your app. [Usage](#usage) says what comes next.

### With Cargo

Run `cargo add` in your project, then build it once.

## Usage

Draw a component where you would draw any other element.

### Themes

Ten themes are bundled, and yours can be a file.

#### Light and dark

Each theme has both, and follows the system unless you choose.

## Questions

Back to the [introduction](#introduction).";

const MARKDOWN: &str = "\
## Releasing a version

Run the checks first, then **tag** the commit; the _pipeline_ does the rest [guide].

- [x] Update the changelog
- [ ] Run `cargo test --workspace`
- [ ] Tag the commit

```rust
fn main() {
    println!(\"released {}\", env!(\"CARGO_PKG_VERSION\"));
}
```

| Step | Where | Minutes |
| :--- | :--- | ---: |
| Build | CI | 6 |
| Publish | crates.io | 1 |

> A release that is hard to undo deserves a second reader.
";

impl Gallery {
    pub(super) fn typography(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(Text::new("Display").role(TextRole::Display2))
            .children((1..=6).map(|level| Heading::new(level, format!("Heading {level}"))))
            .child(Text::new("Large text for introductions.").role(TextRole::Large))
            .child(Text::new(
                "Body text is the default for running copy and descriptions.",
            ))
            .child(
                Text::new("Supporting text adds detail.")
                    .role(TextRole::Supporting)
                    .color(TextColor::Secondary),
            )
            .child(Text::new("Accent text").color(TextColor::Accent))
            .child(Text::new("Disabled text").color(TextColor::Disabled))
            .child(
                Text::new("let tokens = themes::DEFAULT.tokens(Mode::Dark);").role(TextRole::Code),
            )
            .child(
                row()
                    .child(
                        Text::new("Was $40")
                            .strikethrough(true)
                            .color(TextColor::Secondary),
                    )
                    .child(Text::new("$32").weight(TextWeight::Bold).size(TextSize::Lg))
                    .child(Text::new("1,111.11").tabular_numbers(true)),
            )
            .child(
                Text::new(
                    "Long descriptions can stop after two lines and end in an ellipsis, so a \
                 list of cards keeps an even height however much each one says.",
                )
                .max_lines(2)
                .w(px(280.)),
            )
            .child(
                Text::new(
                    "Drag over this text, or double click a word, and copy it: text is \
                 selectable when it asks to be.",
                )
                .selectable("typography-selectable")
                .w(px(280.)),
            )
            .into_any_element()
    }

    pub(super) fn shortcuts(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                row()
                    .child(Kbd::new("mod+k"))
                    .child(Kbd::new("mod+shift+p"))
                    .child(Kbd::new("alt+enter"))
                    .child(Kbd::new("esc")),
            )
            .child(
                row()
                    .child(Kbd::new("up+down+left+right"))
                    .child(Kbd::new("shift+plus"))
                    .child(Kbd::new("ctrl+backspace"))
                    .child(Kbd::new("tab")),
            )
            .into_any_element()
    }

    pub(super) fn quotes(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .max_w(px(420.0))
            .child(Blockquote::new().child("Simplicity is prerequisite for reliability."))
            .child(
                Blockquote::new()
                    .child(
                        "Perfection is achieved not when there is nothing more to add, \
                     but when there is nothing left to take away.",
                    )
                    .cite("Antoine de Saint-Exupéry"),
            )
            .into_any_element()
    }

    pub(super) fn codes(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        row()
            .child(Code::new("cargo run"))
            .child(Code::new("--theme matcha").color(CodeColor::Secondary))
            .child(Code::new("fn main()").size(CodeSize::Inherit))
            .into_any_element()
    }

    pub(super) fn code_blocks(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                CodeBlock::new(
                    "code-rust",
                    "fn main() {\n    // Select a few lines, or copy them all.\n    \
                     let port = 8080;\n    println!(\"listening on {port}\");\n}",
                )
                .language("rust")
                .title("src/main.rs")
                .line_numbers(true)
                .highlight_lines([3]),
            )
            .child(
                CodeBlock::new(
                    "code-json",
                    "{\"name\": \"ocean\", \"radius\": 8, \"dense\": false}",
                )
                .language("json"),
            )
            .child(
                CodeBlock::new(
                    "code-diff",
                    "@@ -12,4 +12,5 @@ fn main()\n     let mut server = Server::new();\n\
                     -    server.listen(80);\n+    let port = 8080;\n\
                     +    server.listen(port);\n     server.run()\n",
                )
                .language("rust")
                .title("src/main.rs")
                .diff(true),
            )
            .child(CodeBlock::new("code-plain", "cargo run -- --theme matcha"))
            .child(
                CodeBlock::new(
                    "code-own",
                    "12:04:07 INFO  listening on port 8080\n\
                     12:04:09 WARN  no certificate, using HTTP\n\
                     12:05:31 ERROR connection reset by peer",
                )
                .title("A language of the app's own")
                .language(CodeLanguage::new("log", log_tokens)),
            )
            .into_any_element()
    }

    pub(super) fn markdown(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let replays = self.markdown_replays;
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(
                // Another document each time, which streams from its
                // start.
                Markdown::new(("markdown", replays), MARKDOWN)
                    .streaming(replays > 0)
                    .sources([(
                        "guide",
                        MarkdownSource::new("Release guide").url("https://github.com"),
                    )]),
            )
            .child(
                Button::new("markdown-replay", "Stream it").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.markdown_replays += 1;
                        cx.notify();
                    },
                )),
            )
            .child(
                // Its `progress` block and its math are drawn here.
                Markdown::new("markdown-custom", MARKDOWN_CUSTOM)
                    .render_code(|code, _, _| {
                        let is_progress = code.language().is_some_and(|it| it == "progress");
                        is_progress.then(|| {
                            let bars = code.code().lines().filter_map(|line| {
                                let (label, percent) = line.split_once(':')?;
                                let percent = percent.trim().parse().ok()?;
                                let label = label.to_owned();
                                Some(ProgressBar::new(label.clone(), label).value(percent))
                            });
                            Card::new().child(VStack::new().gap(SpacingStep::S3).children(bars))
                        })
                    })
                    .render_math(|math, _, _| Text::new(math.value().replace("^2", "²")).italic()),
            )
            .into_any_element()
    }

    pub(super) fn outlines(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .gap_4()
            .h(px(240.0))
            .child(
                ScrollableArea::new("outline-document", "Article")
                    .scroll_handle(self.outline_headings.scroll_handle())
                    .min_w_0()
                    .flex_1()
                    .h_full()
                    .child(
                        Markdown::new("outline-markdown", OUTLINE_DOCUMENT)
                            .headings(&self.outline_headings),
                    ),
            )
            .child(
                div().w(px(200.0)).flex_none().child(
                    Outline::new("outline-demo", OutlineItem::from_markdown(OUTLINE_DOCUMENT))
                        .headings(&self.outline_headings),
                ),
            )
            .into_any_element()
    }

    pub(super) fn links(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                row()
                    .child(
                        Link::new("link-docs", "Documentation")
                            .href("https://github.com/meta/astryx"),
                    )
                    .child(
                        Link::new("link-underlined", "Underlined")
                            .href("https://github.com/meta/astryx")
                            .underline(true),
                    )
                    .child(
                        Link::new("link-external", "Astryx on GitHub")
                            .href("https://github.com/meta/astryx")
                            .external(true),
                    ),
            )
            .child(
                row()
                    .child(
                        Link::new("link-action", "Count a click")
                            .tooltip("Runs an action instead of opening a URL")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.clicks += 1;
                                cx.notify();
                            })),
                    )
                    .child(
                        Link::new("link-secondary", "Secondary")
                            .href("https://github.com/meta/astryx")
                            .color(TextColor::Secondary),
                    )
                    .child(
                        Link::new("link-disabled", "Disabled")
                            .href("https://github.com/meta/astryx")
                            .disabled(true),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn citations(&self, _cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                row()
                    .items_center()
                    .gap_1()
                    .child(Text::new("Revenue grew 12% year over year"))
                    .child(
                        Citation::new("citation-number", 1)
                            .title("Annual report")
                            .url("https://example.com/report")
                            .variant(CitationVariant::Number),
                    )
                    .child(
                        Citation::new("citation-number-inert", 2).variant(CitationVariant::Number),
                    ),
            )
            .child(
                row()
                    .items_center()
                    .gap_2()
                    .child(Citation::new("citation-label", 1).title("Annual report"))
                    .child(
                        Citation::new("citation-icon", 2)
                            .title("Design notes")
                            .url("https://example.com/notes")
                            .icon(Text::new("✦").color(TextColor::Inherit)),
                    )
                    .child(
                        Citation::new("citation-long", 3)
                            .title("Quarterly financial results and outlook for investors")
                            .url("https://example.com/results"),
                    ),
            )
            .into_any_element()
    }
}
