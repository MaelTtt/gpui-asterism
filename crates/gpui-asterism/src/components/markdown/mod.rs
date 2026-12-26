//! Markdown, as Astryx's `Markdown`: its own parser, ported so that a source
//! reads the same, and a renderer for the tree it gives.

mod ast;
mod autolink;
pub(super) mod chips;
mod custom;
pub(super) mod headings;
mod inline;
mod parser;
mod render;
mod reveal;
mod streaming;
mod table;
mod text;

#[cfg(test)]
mod samples;

use std::{collections::HashMap, rc::Rc};

use gpui::{
    App, ElementId, InteractiveElement as _, IntoElement, Length, ParentElement as _,
    Refineable as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, px,
};

use crate::mirror::div;

use self::{
    ast::{Block, Inline},
    custom::Render,
    parser::ParseOptions,
    render::{Prose, Renderer},
    reveal::Reveal,
};
pub use self::{
    custom::{MarkdownCode, MarkdownImage, MarkdownMath},
    headings::MarkdownHeadings,
};
use super::{CitationVariant, CodeLanguage, astryx_values, selection::copy_menu};
use crate::theme::{ActiveTheme as _, ColorExt as _};

type LinkHandler = Rc<dyn Fn(&str, &mut Window, &mut App) -> bool>;

/// Whether a [`Markdown`] is a document of its own or part of a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MarkdownDisplay {
    #[default]
    Block,
    /// Inline content alone, in the font, size and color of the text around
    /// it.
    Inline,
}

astryx_values!(MarkdownDisplay { Block => "block", Inline => "inline" });

/// The space between a [`Markdown`]'s blocks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MarkdownDensity {
    #[default]
    Default,
    Compact,
}

astryx_values!(MarkdownDensity { Default => "default", Compact => "compact" });

/// Where a [`Markdown`]'s prose sits when it is narrower than the room there
/// is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MarkdownContentAlign {
    #[default]
    Start,
    Center,
}

astryx_values!(MarkdownContentAlign { Start => "start", Center => "center" });

/// A source a [`Markdown`] cites, as Astryx's `MarkdownSource`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarkdownSource {
    title: Option<SharedString>,
    url: Option<SharedString>,
    src: Option<SharedString>,
}

impl MarkdownSource {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: Some(title.into()),
            ..Self::default()
        }
    }

    /// The source's address, opened with the platform on a click.
    #[must_use]
    pub fn url(mut self, url: impl Into<SharedString>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// An image (a favicon or logo) before the title.
    #[must_use]
    pub fn src(mut self, src: impl Into<SharedString>) -> Self {
        self.src = Some(src.into());
        self
    }
}

/// How a document is drawn, for its [`Renderer`].
struct Settings {
    density: MarkdownDensity,
    heading_level_start: u8,
    on_link_click: Option<LinkHandler>,
    headings: Option<MarkdownHeadings>,
    code_languages: Vec<CodeLanguage>,
    render_code: Option<Render<MarkdownCode>>,
    render_math: Option<Render<MarkdownMath>>,
    render_image: Option<Render<MarkdownImage>>,
    sources: Option<HashMap<SharedString, MarkdownSource>>,
    citation_variant: CitationVariant,
    content_width: Option<Length>,
    is_centered: bool,
}

/// A Markdown source drawn with Astryx's type and components, as its
/// `Markdown`. Its text can be selected with the pointer and copied.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Markdown::new("notes", "# Release\n\nThis is **bold** and _italic_ text.");
/// ```
#[derive(IntoElement)]
pub struct Markdown {
    id: ElementId,
    source: SharedString,
    display: MarkdownDisplay,
    streaming: bool,
    autolink: bool,
    settings: Settings,
    style: StyleRefinement,
}

impl Markdown {
    pub fn new(id: impl Into<ElementId>, source: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            source: source.into(),
            display: MarkdownDisplay::default(),
            streaming: false,
            autolink: false,
            settings: Settings {
                density: MarkdownDensity::default(),
                heading_level_start: 1,
                on_link_click: None,
                headings: None,
                code_languages: Vec::new(),
                render_code: None,
                render_math: None,
                render_image: None,
                sources: None,
                citation_variant: CitationVariant::default(),
                content_width: Some(px(680.0).into()),
                is_centered: false,
            },
            style: StyleRefinement::default(),
        }
    }

    /// Draws inline content alone, for Markdown inside a line of text.
    #[must_use]
    pub fn display(mut self, display: MarkdownDisplay) -> Self {
        self.display = display;
        self
    }

    #[must_use]
    pub fn density(mut self, density: MarkdownDensity) -> Self {
        self.settings.density = density;
        self
    }

    /// The level `#` stands for, 1 to 6: with 3, `##` is a fourth-level
    /// heading. None is deeper than the sixth.
    #[must_use]
    pub fn heading_level_start(mut self, level: u8) -> Self {
        self.settings.heading_level_start = level.clamp(1, 6);
        self
    }

    /// Whether the source is still being written. However it comes, its text
    /// shows at a steady pace, fading in, and syntax that is not complete is
    /// held back until it is. All of it shows once this is `false`; reduced
    /// motion shows what has come at once.
    #[must_use]
    pub fn streaming(mut self, streaming: bool) -> Self {
        self.streaming = streaming;
        self
    }

    /// Called with a link's address on a click. Return `false` to keep it
    /// from opening. A link without a scheme opens nothing on its own, but
    /// for one to a heading (`#usage`) with [`headings`](Self::headings).
    #[must_use]
    pub fn on_link_click(
        mut self,
        handler: impl Fn(&str, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.settings.on_link_click = Some(Rc::new(handler));
        self
    }

    /// Notes where the document's headings are, for an
    /// [`Outline`](crate::Outline) given the same `headings` to follow, and
    /// makes links to them (`[Usage](#usage)`) scroll there. A heading's id
    /// is its text in lowercase with hyphens, and a number after it when an
    /// earlier one has the same; those in quotes and lists have none.
    #[must_use]
    pub fn headings(mut self, headings: &MarkdownHeadings) -> Self {
        self.settings.headings = Some(headings.clone());
        self
    }

    /// Languages of your own for its code, which a fence names by their name
    /// or one of their identifiers. One that answers to a bundled language's
    /// name stands in for it.
    #[must_use]
    pub fn code_languages(mut self, languages: impl IntoIterator<Item = CodeLanguage>) -> Self {
        self.settings.code_languages = languages.into_iter().collect();
        self
    }

    /// Draws the blocks of code you return an element for in place of the
    /// [`CodeBlock`](crate::CodeBlock) others get: a diagram, a chart, a
    /// block with buttons of your own. While
    /// [`streaming`](Self::streaming), it is called with the code so far.
    ///
    /// ```no_run
    /// # use gpui_asterism::*;
    /// # fn diagram(_: &str) -> Card { Card::new() }
    /// Markdown::new("notes", "```mermaid\ngraph TD; A-->B\n```").render_code(|code, _, _| {
    ///     let is_diagram = code.language().is_some_and(|language| language == "mermaid");
    ///     is_diagram.then(|| diagram(code.code()))
    /// });
    /// ```
    #[must_use]
    pub fn render_code<E: IntoElement>(
        mut self,
        render: impl Fn(&MarkdownCode, &mut Window, &mut App) -> Option<E> + 'static,
    ) -> Self {
        self.settings.render_code = Some(Rc::new(move |code, window, cx| {
            Some(render(code, window, cx)?.into_any_element())
        }));
        self
    }

    /// Reads `$…$` and `$$…$$` as math, and draws it with `render`; without a
    /// renderer they stay text. In a line, an element of its text's height
    /// shares its baseline, and any other is centered on it.
    #[must_use]
    pub fn render_math<E: IntoElement>(
        mut self,
        render: impl Fn(&MarkdownMath, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.settings.render_math = Some(Rc::new(move |math, window, cx| {
            Some(render(math, window, cx).into_any_element())
        }));
        self
    }

    /// Draws every image, in place of loading it from its address: to fetch
    /// it yourself, add a caption, or open it in a
    /// [`Lightbox`](crate::Lightbox).
    #[must_use]
    pub fn render_image<E: IntoElement>(
        mut self,
        render: impl Fn(&MarkdownImage, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.settings.render_image = Some(Rc::new(move |image, window, cx| {
            Some(render(image, window, cx).into_any_element())
        }));
        self
    }

    /// The sources `[id]` and `【id】` cite, by id.
    #[must_use]
    pub fn sources<K: Into<SharedString>>(
        mut self,
        sources: impl IntoIterator<Item = (K, MarkdownSource)>,
    ) -> Self {
        self.settings.sources = Some(
            sources
                .into_iter()
                .map(|(id, source)| (id.into(), source))
                .collect(),
        );
        self
    }

    /// Whether citations show their source's title or a number.
    #[must_use]
    pub fn citation_style(mut self, variant: CitationVariant) -> Self {
        self.settings.citation_variant = variant;
        self
    }

    /// How wide prose grows, 680 pixels by default. Tables and code take
    /// the room there is; [`Length::Auto`] lets prose do so too.
    #[must_use]
    pub fn content_width(mut self, width: impl Into<Length>) -> Self {
        self.settings.content_width = Some(width.into()).filter(|width| *width != Length::Auto);
        self
    }

    #[must_use]
    pub fn content_align(mut self, align: MarkdownContentAlign) -> Self {
        self.settings.is_centered = align == MarkdownContentAlign::Center;
        self
    }

    /// Makes bare addresses links, as GitHub does.
    #[must_use]
    pub fn autolink(mut self, autolink: bool) -> Self {
        self.autolink = autolink;
        self
    }

    fn parse_options(&self) -> ParseOptions {
        ParseOptions {
            sources: self
                .settings
                .sources
                .iter()
                .flat_map(HashMap::keys)
                .map(ToString::to_string)
                .collect(),
            autolink: self.autolink,
            math: self.settings.render_math.is_some(),
        }
    }
}

impl Styled for Markdown {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The source last drawn, read again only when it or how it is read changes.
#[derive(Default)]
struct Parsed {
    key: Option<(SharedString, MarkdownDisplay, bool, ParseOptions)>,
    blocks: Rc<[Block]>,
    inline: Rc<[Inline]>,
}

impl Parsed {
    /// Reads `source`, what is shown of `markdown`'s.
    fn read(&mut self, markdown: &Markdown, source: SharedString) {
        let options = markdown.parse_options();
        let key = (source, markdown.display, markdown.streaming, options);
        if self.key.as_ref() == Some(&key) {
            return;
        }
        let (source, display, streaming, options) = &key;
        self.blocks = Rc::default();
        self.inline = Rc::default();
        match display {
            MarkdownDisplay::Block if *streaming => {
                self.blocks = streaming::parse_streaming(source, options).into();
            }
            MarkdownDisplay::Block => self.blocks = parser::parse(source, options).into(),
            MarkdownDisplay::Inline if *streaming => {
                let source = streaming::trim_inline(source, options.math);
                self.inline = parser::parse_inline(&source, options).into();
            }
            MarkdownDisplay::Inline => self.inline = parser::parse_inline(source, options).into(),
        }
        self.key = Some(key);
    }
}

impl RenderOnce for Markdown {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| {
            (Parsed::default(), Reveal::default())
        });
        let now = cx.background_executor().now();
        let reduce_motion = cx.reduce_motion();
        let tokens = cx.tokens();
        let motion = &tokens.motion;
        let (blocks, inline, fade, is_moving) = state.update(cx, |(parsed, reveal), _| {
            let (source, more) =
                reveal.advance(&self.source, self.streaming, reduce_motion, now, motion);
            parsed.read(&self, source);
            let length = reveal::length_of(&parsed.blocks) + reveal::inline_length(&parsed.inline);
            let fade = reveal.fade(length, now, motion);
            let is_moving = more || fade.is_running();
            (
                parsed.blocks.clone(),
                parsed.inline.clone(),
                fade,
                is_moving,
            )
        });
        if is_moving {
            window.request_animation_frame();
        }
        let anchors = self.settings.headings.as_ref().map(|headings| {
            let ids = headings::heading_ids(&blocks);
            headings.keep(&ids);
            ids
        });
        let mut renderer = Renderer::new(&self.settings, anchors.unwrap_or_default(), fade, cx);
        let root = div().id(self.id.clone()).min_w_0();
        let mut root = match self.display {
            MarkdownDisplay::Inline => {
                root.child(renderer.flow(&inline, &Prose::around(window), cx))
            }
            MarkdownDisplay::Block => {
                let color = cx.tokens().color.text_primary.hsla();
                root.role(Role::Document)
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(renderer.blocks(&blocks, color, cx))
            }
        };
        root.style().refine(&self.style);
        copy_menu(self.id, root, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let markdown = Markdown::new("notes", "# Title")
            .display(MarkdownDisplay::Inline)
            .density(MarkdownDensity::Compact)
            .heading_level_start(9)
            .streaming(true)
            .on_link_click(|_, _, _| false)
            .sources([(
                "report",
                MarkdownSource::new("Report").url("https://example.com"),
            )])
            .citation_style(CitationVariant::Number)
            .content_width(Length::Auto)
            .content_align(MarkdownContentAlign::Center)
            .autolink(true);
        assert_eq!(markdown.display, MarkdownDisplay::Inline);
        assert_eq!(markdown.settings.density, MarkdownDensity::Compact);
        assert_eq!(markdown.settings.heading_level_start, 6);
        assert!(markdown.streaming && markdown.autolink && markdown.settings.is_centered);
        assert!(markdown.settings.on_link_click.is_some());
        assert_eq!(markdown.settings.content_width, None);
        assert_eq!(markdown.settings.citation_variant, CitationVariant::Number);
        assert!(markdown.parse_options().sources.contains("report"));
    }
}
