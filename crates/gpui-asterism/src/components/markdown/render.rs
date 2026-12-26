//! Draws a parsed document: its inline content as [`Flow`]s, its blocks one
//! under the other.

use std::{collections::HashMap, rc::Rc};

use asterism_tokens::{Component, Tokens, TypeStyle};
use gpui::{
    AnyElement, App, DefiniteLength, ElementId, Font, FontStyle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement as _, Length, ParentElement as _, Pixels, Role,
    SharedString, Size, StatefulInteractiveElement as _, Styled as _, StyledImage as _, TextAlign,
    Window, canvas, img, prelude::FluentBuilder as _, px, size,
};

use crate::mirror::{as_direction, div, in_direction, is_rtl, text_align};

use super::{
    MarkdownDensity, Settings,
    ast::{self, Align, Block, Inline, blocks_read_rtl, plain_text, reads_rtl},
    custom::{Custom, MarkdownCode, MarkdownImage, MarkdownMath, Render},
    reveal::Fade,
    table::Grid,
};
use crate::{
    components::{
        Blockquote, Checkbox, CheckboxList, CheckboxListItem, Citation, CitationVariant, CodeBlock,
        ControlSize, List, ListDensity, ListEdge, ListItem, ScrollAxis, ScrollableArea,
        decoration::DecorationLine,
        flow::{
            BoxAlign, BoxContent, BoxPiece, Fill, Flow, FlowFont, FlowLink, Piece, Shade, TextPiece,
        },
        href::open_href,
        list::ListMarker,
    },
    i18n::translate,
    scope::scoped_tokens,
    theme::{ActiveTheme as _, ColorExt as _, FontStack, cut_for_size},
};

/// A list's marker by how many lists it is in, over and over.
const BULLET_MARKERS: [ListMarker; 3] = [ListMarker::Disc, ListMarker::Circle, ListMarker::Square];
const NUMBER_MARKERS: [ListMarker; 3] = [
    ListMarker::Decimal,
    ListMarker::LowerAlpha,
    ListMarker::LowerRoman,
];
/// What a content width in `rem` is a multiple of, as on the web.
const ROOT_FONT_SIZE: f32 = 16.0;

/// The text a block's inline content is set in.
#[derive(Clone)]
pub(super) struct Prose {
    pub font: FlowFont,
    /// The line height as a multiple of the font size, which code takes
    /// against its own size.
    pub leading: f32,
    pub color: Hsla,
    pub align: TextAlign,
}

impl Prose {
    pub(super) fn new(stack: &FontStack, style: &TypeStyle, color: Hsla) -> Self {
        let cut = cut_for_size(&stack.family, style.size);
        Self {
            font: FlowFont {
                font: Font {
                    family: cut.map_or_else(|| stack.family.clone(), Into::into),
                    features: Default::default(),
                    fallbacks: Some(stack.fallbacks.clone()),
                    weight: FontWeight(style.weight),
                    style: FontStyle::Normal,
                },
                size: style.size,
                line_height: style.line_height(),
            },
            leading: style.leading,
            color,
            align: side(is_rtl()),
        }
    }

    /// The text around an inline Markdown.
    pub(super) fn around(window: &Window) -> Self {
        let font = FlowFont::around(window);
        Self {
            leading: font.line_height / font.size,
            font,
            color: window.text_style().color,
            align: text_align(window),
        }
    }
}

/// The side text starts at.
fn side(rtl: bool) -> TextAlign {
    if rtl {
        TextAlign::Right
    } else {
        TextAlign::Left
    }
}

/// What the elements around a piece of text give it.
#[derive(Clone)]
struct Inherited {
    font: FlowFont,
    color: Hsla,
    decorations: Vec<(DecorationLine, Hsla)>,
    link: Option<usize>,
}

/// The flow under construction.
struct Pieces {
    pieces: Vec<Piece>,
    links: Vec<FlowLink>,
}

pub(super) struct Renderer<'a> {
    settings: &'a Settings,
    /// The ids of the document's own headings, until they are drawn.
    anchors: Vec<SharedString>,
    tokens: Rc<Tokens>,
    /// Each cited source's number, in the order they are first cited.
    numbers: HashMap<String, u32>,
    /// How many elements with an identity the document has so far.
    ids: usize,
    /// How many lists are around the block being drawn.
    list_depth: usize,
    /// The page's direction, for a block whose text has none.
    rtl: bool,
    fade: Fade,
}

impl<'a> Renderer<'a> {
    pub(super) fn new(
        settings: &'a Settings,
        anchors: Vec<SharedString>,
        fade: Fade,
        cx: &App,
    ) -> Self {
        Self {
            settings,
            anchors,
            fade,
            tokens: cx.tokens(),
            numbers: HashMap::new(),
            ids: 0,
            list_depth: 0,
            rtl: is_rtl(),
        }
    }

    fn id(&mut self, name: &'static str) -> ElementId {
        self.ids += 1;
        (name, self.ids).into()
    }

    /// `nodes` as one flow set in `prose`.
    pub(super) fn flow(&mut self, nodes: &[Inline], prose: &Prose, cx: &App) -> Flow {
        let mut out = Pieces {
            pieces: Vec::new(),
            links: Vec::new(),
        };
        let inherited = Inherited {
            font: prose.font.clone(),
            color: prose.color,
            decorations: Vec::new(),
            link: None,
        };
        self.inline(nodes, prose, &inherited, &mut out, cx);
        Flow::new(self.id("text"), prose.font.clone(), out.pieces, out.links).align(prose.align)
    }

    fn inline(
        &mut self,
        nodes: &[Inline],
        prose: &Prose,
        inherited: &Inherited,
        out: &mut Pieces,
        cx: &App,
    ) {
        for node in nodes {
            match node {
                Inline::Text(text) => {
                    out.text(text.clone(), self.fade.shades(text), inherited);
                }
                Inline::Math(value) if let Some(render) = self.settings.render_math.clone() => {
                    self.fade.skip(value.len() + 2);
                    out.pieces.push(Piece::Box(BoxPiece {
                        content: BoxContent::Element(self.math(value, false, render)),
                        // One in the text's own font and line height sits on
                        // its baseline, any other in the line's middle.
                        align: BoxAlign::Text(prose.font.clone()),
                        link: inherited.link,
                        text: format!("${value}$").into(),
                    }));
                }
                // Without a renderer for math, its source is shown.
                Inline::Math(value) => {
                    let text = format!("${value}$");
                    let shades = self.fade.shades(&text);
                    out.text(text, shades, inherited);
                }
                // Astryx shows code, images and citations at once.
                Inline::Code(code) => {
                    self.fade.skip(code.len());
                    out.pieces.push(self.code(code, prose, inherited, cx));
                }
                Inline::Strong(content) => {
                    let mut inner = inherited.clone();
                    inner.font.font.weight = FontWeight(self.tokens.font.weight.semibold);
                    self.inline(content, prose, &inner, out, cx);
                }
                Inline::Emphasis(content) => {
                    let mut inner = inherited.clone();
                    inner.font.font.style = FontStyle::Italic;
                    self.inline(content, prose, &inner, out, cx);
                }
                Inline::Delete(content) => {
                    let mut inner = inherited.clone();
                    inner.color = self.tokens.color.text_secondary.hsla();
                    inner
                        .decorations
                        .push((DecorationLine::LineThrough, inner.color));
                    self.inline(content, prose, &inner, out, cx);
                }
                Inline::Link { url, content } if url.is_empty() => {
                    self.inline(content, prose, inherited, out, cx);
                }
                Inline::Link { url, content } => {
                    let mut inner = inherited.clone();
                    inner.color = self.tokens.color.text_accent.hsla();
                    inner
                        .decorations
                        .push((DecorationLine::Underline, inner.color));
                    inner.link = Some(out.links.len());
                    out.links.push(self.link(url, content));
                    self.inline(content, prose, &inner, out, cx);
                }
                Inline::Image { url, alt } if url.is_empty() => {
                    self.fade.skip(alt.len());
                    out.text(format!("[{alt}]"), Vec::new(), inherited);
                }
                Inline::Image { url, alt }
                    if let Some(render) = self.settings.render_image.clone() =>
                {
                    self.fade.skip(alt.len());
                    out.pieces.push(Piece::Box(BoxPiece {
                        content: BoxContent::Element(self.custom_image(url, alt, false, render)),
                        align: BoxAlign::Baseline,
                        link: inherited.link,
                        text: alt.clone().into(),
                    }));
                }
                Inline::Image { url, alt } => {
                    self.fade.skip(alt.len());
                    let piece = self.image(url, alt, inherited);
                    out.pieces.push(piece);
                }
                Inline::Citation(id) => {
                    self.fade.skip(1);
                    let piece = self.citation(id, prose, cx);
                    out.pieces.push(piece);
                }
                Inline::Break => {
                    self.fade.skip(1);
                    out.pieces.push(Piece::Break);
                }
            }
        }
    }

    fn math(&mut self, value: &str, is_block: bool, render: Render<MarkdownMath>) -> AnyElement {
        Custom {
            id: self.id("math"),
            node: MarkdownMath {
                value: value.to_owned().into(),
                is_block,
            },
            render,
            fallback: None,
            is_block,
        }
        .into_any_element()
    }

    fn custom_image(
        &mut self,
        src: &str,
        alt: &str,
        is_block: bool,
        render: Render<MarkdownImage>,
    ) -> AnyElement {
        Custom {
            id: self.id("custom-image"),
            node: MarkdownImage {
                src: src.to_owned().into(),
                alt: alt.to_owned().into(),
            },
            render,
            fallback: None,
            is_block,
        }
        .into_any_element()
    }

    /// Code in running text, as [`Code`](crate::Code) draws it.
    fn code(&self, code: &str, prose: &Prose, inherited: &Inherited, cx: &App) -> Piece {
        let scoped = scoped_tokens(&self.tokens, Component::Code, &[("color", "primary")], cx);
        let t = scoped.as_ref().unwrap_or(&self.tokens);
        let stack = cx.theme().code_font();
        let size = t.text.code.size;
        Piece::Text(TextPiece {
            text: code.to_owned().into(),
            shades: Vec::new(),
            font: FlowFont {
                font: Font {
                    family: stack.family.clone(),
                    fallbacks: Some(stack.fallbacks.clone()),
                    ..inherited.font.font.clone()
                },
                size,
                line_height: prose.leading * size,
            },
            color: t.color.text_primary.hsla(),
            decorations: inherited.decorations.clone(),
            link: inherited.link,
            fill: Some(Fill {
                color: t.color.background_muted.hsla(),
                radius: t.radius.inner,
                padding: t.space.s1,
            }),
        })
    }

    fn link(&self, url: &str, content: &[Inline]) -> FlowLink {
        let url = SharedString::from(url.to_owned());
        let on_link_click = self.settings.on_link_click.clone();
        let headings = self.settings.headings.clone();
        FlowLink {
            name: plain_text(content).into(),
            address: url.clone(),
            leaves_app: has_scheme(&url),
            on_click: Rc::new(move |_, window, cx| {
                let opens = on_link_click
                    .as_ref()
                    .is_none_or(|handler| handler(&url, window, cx));
                if !opens {
                    return;
                }
                // Only an address with a scheme leads out of the app.
                if has_scheme(&url) {
                    open_href(&url, cx);
                } else if let (Some(headings), Some(id)) = (&headings, url.strip_prefix('#')) {
                    headings.scroll_to(id, window);
                }
            }),
        }
    }

    fn image(&mut self, url: &str, alt: &str, inherited: &Inherited) -> Piece {
        let id = self.id("image");
        let (url, alt) = (
            SharedString::from(url.to_owned()),
            SharedString::from(alt.to_owned()),
        );
        let radius = self.tokens.radius.element;
        let text = alt.clone();
        let build = move |size: Option<Size<Pixels>>| {
            let fallback = alt.clone();
            div()
                .id(id.clone())
                .role(Role::Image)
                .aria_label(alt.clone())
                .child(
                    img(url.clone())
                        .rounded(px(radius))
                        .when_some(size, |this, size| this.w(size.width).h(size.height))
                        .with_fallback(move || div().child(fallback.clone()).into_any_element()),
                )
                .into_any_element()
        };
        Piece::Box(BoxPiece {
            content: BoxContent::Image(Rc::new(build)),
            align: BoxAlign::Baseline,
            link: inherited.link,
            text,
        })
    }

    fn citation(&mut self, source_id: &str, prose: &Prose, cx: &App) -> Piece {
        let next = self.numbers.len() as u32 + 1;
        let number = *self.numbers.entry(source_id.to_owned()).or_insert(next);
        let source = self
            .settings
            .sources
            .as_ref()
            .and_then(|sources| sources.get(source_id))
            .cloned()
            .unwrap_or_default();
        let title = source
            .title
            .clone()
            .unwrap_or_else(|| number.to_string().into());
        let variant = self.settings.citation_variant;
        let citation = Citation::new(self.id("citation"), number)
            .variant(variant)
            .title(title.clone())
            .when_some(source.url, Citation::url)
            .when_some(source.src, Citation::src);
        let (align, text) = match variant {
            CitationVariant::Label => (BoxAlign::Middle, title),
            CitationVariant::Number => {
                let supporting = &self.tokens.text.supporting;
                let mut font = Prose::new(cx.theme().body_font(), supporting, prose.color).font;
                font.font.weight = FontWeight(self.tokens.font.weight.semibold);
                (BoxAlign::Super(font), number.to_string().into())
            }
        };
        Piece::Box(BoxPiece {
            content: BoxContent::Element(div().flex().child(citation).into_any_element()),
            align,
            link: None,
            text,
        })
    }

    /// `blocks` one under the other, in text of `color`.
    pub(super) fn blocks(&mut self, blocks: &[Block], color: Hsla, cx: &App) -> Vec<AnyElement> {
        // The space between two blocks is the larger of their margins, as
        // CSS collapses them; the ends of the document have none.
        let mut above = None;
        // Taken here, so the blocks inside these find none.
        let mut anchors = std::mem::take(&mut self.anchors).into_iter();
        blocks
            .iter()
            .map(|block| {
                let anchor = match block {
                    Block::Heading { .. } => anchors.next(),
                    _ => None,
                };
                let [start, end] = self.margins(block);
                let gap = above.map_or(0.0, |above: f32| above.max(start));
                above = Some(end);
                div()
                    .w_full()
                    .min_w_0()
                    .when(gap > 0.0, |this| this.mt(px(gap)))
                    .child(in_direction(self.reads_rtl(block), || {
                        self.block(block, anchor, color, cx)
                    }))
                    .into_any_element()
            })
            .collect()
    }

    /// Whether `block` lays out right to left: prose by its own text, else as
    /// the page does (Astryx's `blockDirection`), and the others as the block
    /// they are in.
    fn reads_rtl(&self, block: &Block) -> bool {
        match block {
            Block::Paragraph(content) | Block::Heading { content, .. } => {
                reads_rtl(content).unwrap_or(self.rtl)
            }
            Block::Quote(blocks) => blocks_read_rtl(blocks).unwrap_or(self.rtl),
            Block::Code { .. }
            | Block::Math(_)
            | Block::List(_)
            | Block::Table(_)
            | Block::Rule
            | Block::Image { .. } => is_rtl(),
        }
    }

    /// The space above and below a block, from `Markdown.tsx`'s
    /// `getElementSpacing`.
    fn margins(&self, block: &Block) -> [f32; 2] {
        let s = &self.tokens.space;
        match (self.settings.density, block) {
            (MarkdownDensity::Default, Block::Heading { depth: 1..=3, .. }) => [s.s6, s.s3],
            (MarkdownDensity::Default, Block::Heading { .. }) => [s.s4, s.s2],
            (
                MarkdownDensity::Default,
                Block::Paragraph(_) | Block::List(_) | Block::Image { .. },
            ) => [s.s3; 2],
            (
                MarkdownDensity::Default,
                Block::Code { .. } | Block::Math(_) | Block::Quote(_) | Block::Table(_),
            ) => [s.s4; 2],
            (MarkdownDensity::Default, Block::Rule) => [s.s6; 2],
            (MarkdownDensity::Compact, Block::Heading { depth: 1..=3, .. }) => [s.s4, s.s2],
            (MarkdownDensity::Compact, Block::Heading { .. }) => [s.s3, s.s1],
            (MarkdownDensity::Compact, Block::Paragraph(_) | Block::List(_)) => [s.s1; 2],
            (
                MarkdownDensity::Compact,
                Block::Code { .. }
                | Block::Math(_)
                | Block::Quote(_)
                | Block::Table(_)
                | Block::Image { .. },
            ) => [s.s2; 2],
            (MarkdownDensity::Compact, Block::Rule) => [s.s3; 2],
        }
    }

    /// A box no wider than prose may be.
    fn prose_box(&self) -> crate::mirror::Div {
        div()
            .w_full()
            .min_w_0()
            .when_some(self.settings.content_width, |this, width| this.max_w(width))
            .when(self.settings.is_centered, |this| this.mx_auto())
    }

    fn body(&self, color: Hsla, cx: &App) -> Prose {
        let style = TypeStyle {
            weight: self.tokens.font.weight.normal,
            ..self.tokens.text.body
        };
        Prose::new(cx.theme().body_font(), &style, color)
    }

    fn block(
        &mut self,
        block: &Block,
        anchor: Option<SharedString>,
        color: Hsla,
        cx: &App,
    ) -> AnyElement {
        match block {
            Block::Paragraph(content) => {
                let prose = self.body(color, cx);
                let flow = self.flow(content, &prose, cx);
                self.prose_box().child(flow).into_any_element()
            }
            Block::Heading { depth, content } => self.heading(*depth, content, anchor, cx),
            Block::Quote(blocks) => {
                let color = self.tokens.color.text_secondary.hsla();
                let content = self.blocks(blocks, color, cx);
                // Astryx's Blockquote has inline margins of its own, which
                // win over the ones that would center it.
                self.prose_box()
                    .ml_0()
                    .child(Blockquote::new().children(content))
                    .into_any_element()
            }
            Block::Rule => {
                let t = &self.tokens;
                div()
                    .w_full()
                    .border_t(px(t.size.border_width))
                    .border_color(t.color.border.hsla())
                    .into_any_element()
            }
            Block::Image { url, alt }
                if !url.is_empty()
                    && let Some(render) = self.settings.render_image.clone() =>
            {
                self.fade.skip(alt.len());
                self.custom_image(url, alt, true, render)
            }
            Block::Math(value) if let Some(render) = self.settings.render_math.clone() => {
                self.fade.skip(value.len() + 4);
                self.math(value, true, render)
            }
            Block::Image { url, alt } => {
                let image = Inline::Image {
                    url: url.clone(),
                    alt: alt.clone(),
                };
                let prose = self.body(color, cx);
                self.flow(&[image], &prose, cx).into_any_element()
            }
            Block::Math(value) => {
                let prose = self.body(color, cx);
                self.flow(&[Inline::Text(format!("$${value}$$"))], &prose, cx)
                    .into_any_element()
            }
            Block::Code {
                language,
                is_diff,
                text,
            } => self.code_block(language.as_deref(), *is_diff, text),
            Block::List(list) => self.list(list, cx),
            Block::Table(table) => self.table(table, cx),
        }
    }

    fn code_block(&mut self, language: Option<&str>, is_diff: bool, text: &str) -> AnyElement {
        self.fade.skip(text.len());
        let block = self.default_code_block(language, is_diff, text);
        let Some(render) = self.settings.render_code.clone() else {
            return block;
        };
        Custom {
            id: self.id("custom-code"),
            node: MarkdownCode {
                code: text.to_owned().into(),
                language: language.map(|language| language.to_owned().into()),
                is_diff,
            },
            render,
            fallback: Some(block),
            is_block: true,
        }
        .into_any_element()
    }

    fn default_code_block(
        &mut self,
        language: Option<&str>,
        is_diff: bool,
        text: &str,
    ) -> AnyElement {
        let block = CodeBlock::new(self.id("code"), text.to_owned())
            .diff(is_diff)
            .when_some(language, |this, language| {
                // As in Astryx, the last one listed wins.
                let mut own = self.settings.code_languages.iter().rev();
                match own.find(|own| own.answers_to(language)) {
                    Some(own) => this.language(own.clone()),
                    None => this.language(language.to_owned()),
                }
            })
            .collapsible(true)
            .wrapped(true);
        // `min-width: min(<content width>, 100%)`.
        let block = match self.settings.content_width {
            Some(Length::Definite(DefiniteLength::Absolute(width))) => {
                block.min_width(width.to_pixels(px(ROOT_FONT_SIZE)))
            }
            _ => block,
        };
        div()
            .flex()
            .w_full()
            .when(self.settings.is_centered, |this| this.justify_center())
            .child(block)
            .into_any_element()
    }

    fn list(&mut self, list: &ast::List, cx: &App) -> AnyElement {
        let is_task_list = list.items.iter().all(|item| {
            item.checked.is_some()
                && item
                    .blocks
                    .iter()
                    .all(|block| matches!(block, Block::Paragraph(_)))
        });
        let task_list = translate(cx, "@astryx.markdown.taskList", &[]);
        let id = self.id("list");
        let content = if is_task_list && !list.items.is_empty() {
            let mut checked = Vec::new();
            let items: Vec<_> = list
                .items
                .iter()
                .enumerate()
                .map(|(ix, item)| {
                    let value = SharedString::from(format!("task-{ix}"));
                    if item.checked == Some(true) {
                        checked.push(value.clone());
                    }
                    let rtl = blocks_read_rtl(&item.blocks).unwrap_or(self.rtl);
                    CheckboxListItem::new(value, item_label(item).unwrap_or_default())
                        .direction(rtl)
                        .content(as_direction(rtl, || self.item_content(item, cx)))
                })
                .collect();
            CheckboxList::new(id, task_list)
                .label_hidden(true)
                .value(checked)
                .read_only(true)
                .density(ListDensity::Compact)
                .flush()
                .items(items)
                .into_any_element()
        } else {
            let markers = match list.start {
                Some(_) => NUMBER_MARKERS,
                None => BULLET_MARKERS,
            };
            // CSS counters are 32-bit integers.
            let start = list
                .start
                .map_or(1, |start| i32::try_from(start).unwrap_or(i32::MAX));
            let mut out = List::new(id)
                .density(ListDensity::Compact)
                .edge(ListEdge::Flush)
                .marker(markers[self.list_depth % markers.len()])
                .start(start.into());
            for item in &list.items {
                let label = item_label(item);
                let task = item.checked.map(|checked| {
                    let name = label.clone().unwrap_or_else(|| task_list.clone());
                    Checkbox::new(self.id("task"), name)
                        .size(ControlSize::Sm)
                        .checked(checked)
                        .label_hidden(true)
                        .read_only(true)
                });
                let rtl = blocks_read_rtl(&item.blocks).unwrap_or(self.rtl);
                let content = as_direction(rtl, || self.item_content(item, cx));
                out = out.item(
                    ListItem::new(self.id("item"), label.unwrap_or_default())
                        .direction(rtl)
                        .content(content)
                        .when_some(task, ListItem::task),
                );
            }
            out.into_any_element()
        };
        self.prose_box().child(content).into_any_element()
    }

    /// An item's text alone, or its blocks.
    fn item_content(&mut self, item: &ast::ListItem, cx: &App) -> AnyElement {
        let color = self.tokens.color.text_primary.hsla();
        if let [Block::Paragraph(content)] = item.blocks.as_slice() {
            let prose = self.body(color, cx);
            return self.flow(content, &prose, cx).into_any_element();
        }
        self.list_depth += 1;
        let blocks = self.blocks(&item.blocks, color, cx);
        self.list_depth -= 1;
        div()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .children(blocks)
            .into_any_element()
    }

    fn table(&mut self, table: &ast::Table, cx: &App) -> AnyElement {
        let tokens = self.tokens.clone();
        let t = &tokens;
        let label = TypeStyle {
            weight: t.font.weight.semibold,
            ..t.text.label
        };
        let header = Prose::new(
            cx.theme().body_font(),
            &label,
            t.color.text_secondary.hsla(),
        );
        let body = self.body(t.color.text_primary.hsla(), cx);
        let mut row = |cells: &[Vec<Inline>], prose: &Prose| {
            cells
                .iter()
                .enumerate()
                .map(|(ix, cell)| {
                    let rtl = reads_rtl(cell).unwrap_or(self.rtl);
                    // An explicit side is the table's, whatever the cell's
                    // own direction.
                    let align = match table.align.get(ix).copied().flatten() {
                        None => side(rtl),
                        Some(Align::Left) => side(is_rtl()),
                        Some(Align::Center) => TextAlign::Center,
                        Some(Align::Right) => side(!is_rtl()),
                    };
                    as_direction(rtl, || self.flow(cell, prose, cx)).align(align)
                })
                .collect()
        };
        let mut rows: Vec<Vec<Flow>> = vec![row(&table.header, &header)];
        rows.extend(table.rows.iter().map(|cells| row(cells, &body)));
        let name = translate(cx, "@astryx.table.label", &[]);
        let grid = Grid {
            id: self.id("grid"),
            name: name.clone(),
            floors: table.column_floors(),
            header_font: header.font,
            rows,
            padding: size(t.space.s2, t.space.s2),
            border: t.size.border_width,
            border_color: t.color.border.hsla(),
        };
        div()
            .w_full()
            .child(
                ScrollableArea::new(self.id("table"), name)
                    .axis(ScrollAxis::Inline)
                    .wraps()
                    .ring_inside([0.0, 0.0])
                    .child(grid),
            )
            .into_any_element()
    }

    fn heading(
        &mut self,
        depth: u8,
        content: &[Inline],
        anchor: Option<SharedString>,
        cx: &App,
    ) -> AnyElement {
        let level = (depth + self.settings.heading_level_start - 1).min(6);
        let t = &self.tokens;
        let style = match level {
            1 => t.text.heading_1,
            2 => t.text.heading_2,
            3 => t.text.heading_3,
            4 => t.text.heading_4,
            5 => t.text.heading_5,
            _ => t.text.heading_6,
        };
        let color = t.color.text_primary.hsla();
        let prose = Prose::new(cx.theme().heading_font(), &style, color);
        let id = self.id("heading");
        let flow = self.flow(content, &prose, cx);
        self.prose_box()
            .when_some(
                self.settings.headings.clone().zip(anchor),
                |this, (headings, anchor)| {
                    this.relative().child(
                        canvas(
                            move |bounds, _, _| headings.place(anchor, bounds.top()),
                            |_, (), _, _| {},
                        )
                        .absolute()
                        .top_0()
                        .size_0(),
                    )
                },
            )
            .id(id)
            .role(Role::Heading)
            .aria_level(level.into())
            .aria_label(SharedString::from(plain_text(content)))
            .child(flow)
            .into_any_element()
    }
}

/// What names an item's checkbox: the text of its first paragraph.
fn item_label(item: &ast::ListItem) -> Option<SharedString> {
    item.blocks.iter().find_map(|block| match block {
        Block::Paragraph(content) => Some(plain_text(content).into()),
        _ => None,
    })
}

impl Pieces {
    fn text(&mut self, text: String, shades: Vec<Shade>, inherited: &Inherited) {
        self.pieces.push(Piece::Text(TextPiece {
            text: text.into(),
            shades,
            font: inherited.font.clone(),
            color: inherited.color,
            decorations: inherited.decorations.clone(),
            link: inherited.link,
            fill: None,
        }));
    }
}

fn has_scheme(url: &str) -> bool {
    url.split_once(':').is_some_and(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
    })
}
