//! The gallery's pages, laid out like Astryx's website
//! (<https://astryx.atmeta.com>): the component library with one page per
//! component, templates, and a page to make a theme.

use gpui_asterism::{
    prelude::FluentBuilder as _,
    tokens::{Mode, Tokens, themes},
    *,
};

use std::{
    cell::RefCell,
    cmp::Ordering,
    collections::HashMap,
    rc::Rc,
    sync::{Arc, LazyLock},
};

use crate::{Gallery, templates::Template};

/// The top of each overview tile when last painted, with the overview's
/// vertical scroll offset at the time.
pub(crate) type TileTops = Rc<RefCell<HashMap<&'static str, (Pixels, Pixels)>>>;

/// The height of an overview tile's preview, at the top of the tile.
const TILE_PREVIEW: Pixels = px(220.0);

fn preview_in_view(top: Pixels, view: &Bounds<Pixels>) -> bool {
    top < view.bottom() && top + TILE_PREVIEW > view.top()
}

const REPOSITORY: &str = "https://github.com/maelttt/gpui-asterism";

/// The top bar's value for the theme of the Themes page, whose name may be a
/// bundled theme's too.
const OWN_THEME: &str = "own theme";

/// The library's categories, in the order Astryx's website lists them.
const CATEGORIES: [&str; 10] = [
    "Action",
    "Chat",
    "Container",
    "Content",
    "Feedback & Status",
    "Form Controls",
    "Layout",
    "Navigation",
    "Overlay",
    "Table & List",
];

/// The category Astryx's website files a gallery example under.
fn category(title: &str) -> &'static str {
    match title {
        "Button" | "ButtonGroup" | "ToggleButton" | "DropdownMenu" | "ContextMenu" | "Link"
        | "SegmentedControl" => "Action",
        "ChatComposer" | "ChatLayout" | "ChatMessageList" | "CommentPin" => "Chat",
        "Card" | "ClickableCard" | "SelectableCard" | "SelectableCardGroup" | "Collapsible" => {
            "Container"
        }
        "Avatar" | "Blockquote" | "Citation" | "Code" | "CodeBlock" | "EmptyState" | "Markdown"
        | "Typography" | "Icon" | "Kbd" | "Thumbnail" | "Timer" | "Timestamp" | "Token" => {
            "Content"
        }
        "Badge" | "Banner" | "ProgressBar" | "Skeleton" | "Spinner" | "StatusDot"
        | "FieldStatus" | "Toast" => "Feedback & Status",
        "Switch and Checkbox"
        | "Calendar"
        | "CheckboxList"
        | "DateInput"
        | "DateRangeInput"
        | "DateTimeInput"
        | "FileInput"
        | "RadioList"
        | "Selector"
        | "MultiSelector"
        | "ComplexSelector"
        | "NumberInput"
        | "PowerSearch"
        | "Slider"
        | "TextArea"
        | "TextInput"
        | "TimeInput"
        | "Tokenizer"
        | "TransferList"
        | "TransferListSelector"
        | "Typeahead"
        | "InputGroup" => "Form Controls",
        "Breadcrumbs" | "Pagination" | "SideNav" | "TabList" | "NavIcon" | "Outline"
        | "Stepper" | "TopNav" => "Navigation",
        "Dialog" | "AlertDialog" | "BottomSheet" | "CommandPalette" | "Drawer" | "Overlay"
        | "Popover" | "Tooltip" | "HoverCard" | "Lightbox" => "Overlay",
        "List" | "MetadataList" | "Table" | "TreeList" => "Table & List",
        _ => "Layout",
    }
}

/// The order of two titles, whatever their case. The pages sort theirs every
/// frame, so without the copies `to_lowercase` makes.
fn alphabetical(a: &str, b: &str) -> Ordering {
    let a = a.bytes().map(|b| b.to_ascii_lowercase());
    a.cmp(b.bytes().map(|b| b.to_ascii_lowercase()))
}

/// The import an example's components need.
fn usage(title: &str) -> String {
    let names = match title {
        "Typography" => "Heading, Text, VisuallyHidden".to_owned(),
        "Resizable" => "Resizable, ResizableState".to_owned(),
        "Toast" => "Toast, ToastOptions, ToastViewport, show_toast".to_owned(),
        "ChatMessageList" => "ChatMessage, ChatMessageBubble, ChatMessageList, \
             ChatComposerToken, ChatMessageMetadata, ChatMessageSender, ChatSystemMessage, \
             ChatTokenizedText, ChatToolCall, ChatToolCalls"
            .to_owned(),
        "ChatComposer" => "ChatComposer, ChatComposerDrawer, ChatComposerInput, \
             ChatComposerStatus, ChatComposerToken, ChatComposerTrigger, SearchableItem"
            .to_owned(),
        "ChatLayout" => "ChatComposer, ChatLayout, ChatMessage, ChatMessageBubble, \
             ChatMessageList, ChatMessageSender"
            .to_owned(),
        "AppShell" => "AppShell, AppShellBreakpoint, NavIcon, SideNav, SideNavItem, TopNav, \
             TopNavHeading, TopNavItem"
            .to_owned(),
        "SideNav" => "Divider, NavHeadingMenu, NavHeadingMenuItem, SideNav, SideNavHeading, \
             SideNavItem, SideNavSection"
            .to_owned(),
        "TopNav" => "NavHeadingMenu, NavHeadingMenuItem, NavIcon, TopNav, TopNavHeading, \
             TopNavItem, TopNavMegaMenu, TopNavMegaMenuFeaturedCard, TopNavMegaMenuItem, TopNavMenu, TopNavMenuItem"
            .to_owned(),
        "CommentPin" => "CommentPin, CommentUser".to_owned(),
        "Icon" => "Icon, IconColor, IconName, IconSize".to_owned(),
        "Lightbox" => "Lightbox, LightboxMedia".to_owned(),
        "Grid" => "Grid, GridColumns, GridSpan".to_owned(),
        "Outline" => "Outline, OutlineItem".to_owned(),
        "ContextMenu" => "ContextMenu, ContextMenuItem".to_owned(),
        "Stepper" => "Step, Stepper".to_owned(),
        "Calendar" => "Calendar, Date, DateRange".to_owned(),
        "DateInput" => "Date, DateInput, DateInputFormat".to_owned(),
        "DateRangeInput" => "Date, DateRange, DateRangeInput, DateRangePreset".to_owned(),
        "DateTimeInput" => "DateTime, DateTimeInput, HourFormat".to_owned(),
        "TimeInput" => "HourFormat, Time, TimeInput".to_owned(),
        "TreeList" => "TreeList, TreeListItem".to_owned(),
        "CommandPalette" => "CommandPalette, SearchableItem".to_owned(),
        "FileInput" => "FileInput, FileInputMode".to_owned(),
        "PowerSearch" => {
            "PowerSearch, PowerSearchConfig, PowerSearchField, PowerSearchFilter".to_owned()
        }
        "Tokenizer" => "SearchableItem, Tokenizer".to_owned(),
        "BottomSheet" => "BottomSheet, BottomSheetHeight".to_owned(),
        "Carousel" => "Carousel, CarouselHandle".to_owned(),
        "TransferList" => "Reorderable, TransferList, TransferListOption".to_owned(),
        "TransferListSelector" => {
            "Reorderable, TransferListCommitBehavior, TransferListOption, TransferListSelector"
                .to_owned()
        }
        "Typeahead" => "SearchableItem, Typeahead, TypeaheadItem".to_owned(),
        "SelectableCardGroup" => "SelectableCard, SelectableCardGroup".to_owned(),
        other => other.replace(" and ", ", "),
    };
    if names.contains(',') {
        format!("use gpui_asterism::{{{names}}};")
    } else {
        format!("use gpui_asterism::{names};")
    }
}

/// One component's live example.
pub(crate) struct Demo {
    title: &'static str,
    description: &'static str,
    /// The example, when the page shows it.
    element: Option<AnyElement>,
}

impl Demo {
    pub(crate) fn new(
        title: &'static str,
        description: &'static str,
        element: Option<impl IntoElement>,
    ) -> Self {
        Self {
            title,
            description,
            element: element.map(IntoElement::into_any_element),
        }
    }
}

/// Which demos the page shows, so that a frame builds no others.
pub(crate) enum ShownDemos {
    None,
    One(SharedString),
    /// The overview's tiles in view.
    InView {
        tiles: TileTops,
        viewport: Bounds<Pixels>,
        scroll_y: Pixels,
    },
}

impl ShownDemos {
    pub(crate) fn has(&self, title: &str) -> bool {
        match self {
            Self::None => false,
            Self::One(shown) => shown == title,
            // A tile shows its example when its preview has not been painted
            // yet or, moved by the scroll since, is in view. One that a
            // resize brings into view asks for another frame when painted.
            Self::InView {
                tiles,
                viewport,
                scroll_y,
            } => {
                let Some(&(top, at)) = tiles.borrow().get(title) else {
                    return true;
                };
                viewport.size.height <= Pixels::ZERO
                    || preview_in_view(top + (*scroll_y - at), viewport)
            }
        }
    }
}

/// A page of the gallery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    /// The component library: its overview, or one component's page by
    /// title.
    Components(Option<SharedString>),
    /// The templates: their index, or one template full size.
    Templates(Option<Template>),
    /// The theme editor.
    Themes,
}

impl Default for Page {
    fn default() -> Self {
        Self::Components(None)
    }
}

impl Page {
    /// Parses `components`, `components/<title>`, `templates`,
    /// `templates/<name>` or `themes`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        let (head, tail) = match name.split_once('/') {
            Some((head, tail)) => (head, Some(tail)),
            None => (name, None),
        };
        Some(match (head, tail) {
            ("components", None) => Self::Components(None),
            ("components", Some(title)) => Self::Components(Some(title.to_owned().into())),
            ("templates", None) => Self::Templates(None),
            ("templates", Some(name)) => Self::Templates(Some(
                Template::ALL
                    .into_iter()
                    .find(|t| t.slug().eq_ignore_ascii_case(name))?,
            )),
            ("themes", None) => Self::Themes,
            _ => return None,
        })
    }

    /// The top bar entry the page sits under.
    fn section(&self) -> &'static str {
        match self {
            Self::Components(_) => "components",
            Self::Templates(_) => "templates",
            Self::Themes => "themes",
        }
    }
}

/// The project's logo. GPUI rasterizes an SVG at the size it declares, then
/// scales that without mipmaps, so it declares the size it is shown at.
fn logo() -> Arc<Image> {
    static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
        let svg = include_str!("../../../docs/logo.svg").replacen(
            r#" width="128" height="128""#,
            &format!(r#" width="{LOGO_SIZE}" height="{LOGO_SIZE}""#),
            1,
        );
        Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()))
    });
    LOGO.clone()
}

const LOGO_SIZE: f32 = 28.0;

fn wordmark(t: &Tokens) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(t.space.s2))
        .child(img(logo()).size(px(LOGO_SIZE)))
        .child(Text::new("gpui-asterism").weight(TextWeight::Semibold))
}

/// A cover over a live preview: a press anywhere on it runs `on_click`
/// instead of reaching the controls the preview shows. It is a link named
/// `label`, in the tab order, ringed while it has keyboard focus. The wheel
/// over it scrolls `page`, the container the preview sits in, gliding with
/// the container's `glide`.
fn preview_link(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    t: &Tokens,
    (page, glide): (ScrollHandle, ScrollGlide),
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> base::Button {
    let ring = t.focus.outline_color.hsla();
    let width = t.focus.outline_width;
    base::Button::new(id)
        .role(Role::Link)
        .accessibility_label(label)
        .absolute()
        .inset_0()
        .occlude()
        .rounded(px(t.radius.container))
        .cursor_pointer()
        .focus_visible(move |style| style.border(px(width)).border_color(ring))
        // Occluding the preview also hides the page's own scroll container
        // from the wheel, and letting the wheel through would scroll any
        // container inside the preview instead, so the cover scrolls the
        // page itself.
        .on_scroll(move |event, window, cx| {
            glide.scroll(&page, event, window, cx);
            cx.stop_propagation();
        })
        .on_click(on_click)
}

const NAV_WIDTH: Pixels = px(220.0);

/// Whether the window is too narrow for the sidebar and the top bar's links,
/// which a menu holds then.
pub(crate) fn is_narrow(window: &Window) -> bool {
    window.viewport_size().width < px(768.0)
}

/// How many tiles or cards fit side by side.
fn tile_columns(window: &Window) -> u16 {
    match f32::from(window.viewport_size().width) {
        ..560.0 => 1,
        560.0..1000.0 => 2,
        _ => 3,
    }
}

/// The space beside a page's content.
fn page_margin(window: &Window, t: &Tokens) -> Pixels {
    px(if is_narrow(window) {
        t.space.s4
    } else {
        t.space.s8
    })
}

/// The library's sidebar: a search and a link to each component. A view of
/// its own, so the frames of the page beside it do not rebuild it.
pub(crate) struct Nav {
    gallery: WeakEntity<Gallery>,
    titles: Vec<&'static str>,
}

impl Nav {
    fn link(
        &self,
        id: SharedString,
        label: &'static str,
        target: Option<SharedString>,
        shown: &Page,
    ) -> Button {
        let gallery = self.gallery.clone();
        let page = Page::Components(target);
        Button::new(id, label)
            .variant(ButtonVariant::Ghost)
            .size(ElementSize::Sm)
            .selected(page == *shown)
            .justify_start()
            .w_full()
            .on_click(move |_, _, cx| {
                gallery
                    .update(cx, |gallery, cx| gallery.show(page.clone(), cx))
                    .ok();
            })
    }
}

impl Render for Nav {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let Some(gallery) = self.gallery.upgrade() else {
            return div();
        };
        let (page, search, scroll) = {
            let gallery = gallery.read(cx);
            (
                gallery.page.clone(),
                gallery.component_query.clone(),
                gallery.nav_scroll.clone(),
            )
        };
        let t = cx.tokens();
        let query = search.to_lowercase();
        let links = self
            .titles
            .iter()
            .filter(|title| title.to_lowercase().contains(&query))
            .map(|&title| {
                let id = SharedString::from(format!("nav-{title}"));
                self.link(id, title, Some(title.into()), &page)
            });
        // The search stays above the list as it scrolls.
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div().flex_none().p(px(t.space.s2)).child(
                    TextInput::new("component-search", "Search components")
                        .label_hidden(true)
                        .size(ElementSize::Sm)
                        .placeholder("Search components…")
                        .start_icon_named("search")
                        .has_clear(true)
                        .value(search)
                        .on_change({
                            let gallery = self.gallery.clone();
                            move |value: &SharedString, _, cx| {
                                gallery
                                    .update(cx, |gallery, cx| {
                                        gallery.component_query = value.clone();
                                        // The tiles move; until the next
                                        // frame places them, build them all.
                                        gallery.tile_tops.borrow_mut().clear();
                                        gallery.nav_changed(cx);
                                        cx.notify();
                                    })
                                    .ok();
                            }
                        }),
                ),
            )
            .child(
                div()
                    .id("components-nav")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .contain_scroll(&scroll)
                    .restrict_scroll_to_axis()
                    .gap(px(t.space.s0_5))
                    .px(px(t.space.s2))
                    .pb(px(t.space.s2))
                    .child(self.link("nav-overview".into(), "Overview", None, &page))
                    .children(links)
                    .show_scrollbar(&scroll),
            )
    }
}

impl Gallery {
    /// A click handler showing `page`.
    fn go(
        page: Page,
        cx: &mut Context<'_, Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |this, _: &ClickEvent, _, cx| this.show(page.clone(), cx))
    }

    fn show(&mut self, page: Page, cx: &mut Context<'_, Self>) {
        if self.page != page {
            self.page_scroll.set_offset(Point::default());
            if page == Page::Themes {
                self.theme_editor(cx)
                    .update(cx, |editor, cx| editor.enter(cx));
            }
        }
        self.page = page;
        self.menu_open = false;
        self.nav_changed(cx);
        cx.notify();
    }

    pub(crate) fn shown_demos(&self) -> ShownDemos {
        match &self.page {
            Page::Components(Some(title)) => ShownDemos::One(title.clone()),
            Page::Components(None) => ShownDemos::InView {
                tiles: self.tile_tops.clone(),
                viewport: self.overview_scroll.bounds(),
                scroll_y: self.overview_scroll.offset().y,
            },
            Page::Templates(_) | Page::Themes => ShownDemos::None,
        }
    }

    /// Redraws the sidebar, which does not follow the gallery's own redraws.
    fn nav_changed(&self, cx: &mut App) {
        if let Some(nav) = &self.nav {
            nav.update(cx, |_, cx| cx.notify());
        }
    }

    pub(crate) fn site(
        &mut self,
        demos: Vec<Demo>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let body = match self.page.clone() {
            Page::Components(selected) => self.components(selected, demos, window, cx),
            Page::Templates(None) => self.templates_index(window, cx),
            Page::Templates(Some(template)) => self.template_page(template, window, cx),
            Page::Themes => self.theme_editor(cx).into_any_element(),
        };
        let narrow = is_narrow(window);
        div()
            .flex()
            .flex_col()
            .size_full()
            .asterism_page(cx)
            .bg(cx.tokens().color.background_surface.hsla())
            .child(self.top_bar(narrow, cx))
            .child(div().flex().flex_1().min_h_0().child(body))
            .when(narrow, |this| this.child(self.menu(cx)))
            .child(ToastViewport::new())
            .into_any_element()
    }

    /// The links of the top bar.
    fn section_links(&self, cx: &mut Context<'_, Self>) -> Vec<Button> {
        [
            ("top-components", "Components", Page::Components(None)),
            ("top-templates", "Templates", Page::Templates(None)),
            ("top-themes", "Themes", Page::Themes),
        ]
        .map(|(id, label, page)| {
            Button::new(id, label)
                .variant(ButtonVariant::Ghost)
                .size(ElementSize::Sm)
                .selected(page.section() == self.page.section())
                .on_click(Self::go(page, cx))
        })
        .into()
    }

    /// A narrow window's menu: the top bar's links, and the library's
    /// sidebar under them.
    fn menu(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let links = self
            .section_links(cx)
            .into_iter()
            .map(|link| link.justify_start().w_full());
        let library = matches!(self.page, Page::Components(_));
        let s2 = px(cx.tokens().space.s2);
        MobileNav::new("site-menu")
            .title("gpui-asterism")
            .side(MobileNavSide::Start)
            .open(self.menu_open)
            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                this.menu_open = *open;
                cx.notify();
            }))
            .child(div().flex().flex_col().px(s2).children(links))
            .children(
                self.nav
                    .clone()
                    .filter(|_| library)
                    .map(|nav| div().pt(s2).child(Divider::horizontal()).child(nav)),
            )
    }

    fn top_bar(&self, narrow: bool, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let t = cx.tokens();
        let own = self
            .theme_editor
            .as_ref()
            .filter(|editor| editor.read(cx).edited());
        let active_theme = match cx.theme().source() {
            ThemeSource::Shared(_) if own.is_some() => OWN_THEME.into(),
            theme => theme.name.clone(),
        };
        let own = own.map(|editor| SelectorOption::new(OWN_THEME, editor.read(cx).name()));
        let dark = cx.theme().mode() == Mode::Dark;
        let home = Self::go(Page::Components(None), cx);
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(56.0))
            .px(px(t.space.s4))
            .gap(px(t.space.s4))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s2))
                    .when(narrow, |this| {
                        this.child(
                            Button::new("top-menu", "Open navigation")
                                .variant(ButtonVariant::Ghost)
                                .size(ElementSize::Sm)
                                .icon_only(true)
                                .icon(Icon::new(IconName::Menu))
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.menu_open = true;
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        div()
                            .id("top-home")
                            .cursor_pointer()
                            .on_click(home)
                            .child(wordmark(&t)),
                    ),
            )
            .when(!narrow, |this| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(t.space.s1))
                        .children(self.section_links(cx)),
                )
            })
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(t.space.s2))
                    // The Themes page has a choice of its own, which keeps
                    // the changes made there.
                    .when(self.page != Page::Themes, |this| {
                        this.child(
                            Selector::new("top-theme", "Theme")
                                .label_hidden(true)
                                .size(ElementSize::Sm)
                                .variant(SelectorVariant::Ghost)
                                .value(active_theme)
                                .options(own)
                                .options(
                                    themes::ALL.iter().map(|theme| {
                                        SelectorOption::new(&*theme.name, &*theme.name)
                                    }),
                                )
                                .on_change(cx.listener(|this, name: &SharedString, _, cx| {
                                    if name == OWN_THEME {
                                        this.theme_editor(cx)
                                            .update(cx, |editor, cx| editor.apply(cx));
                                    } else if let Some(theme) = themes::by_name(name) {
                                        Theme::set_theme(theme, cx);
                                    }
                                })),
                        )
                    })
                    .child(
                        IconButton::new(
                            "top-mode",
                            if dark { "Light mode" } else { "Dark mode" },
                            if dark { "☀" } else { "☾" },
                        )
                        .variant(ButtonVariant::Ghost)
                        .size(ElementSize::Sm)
                        .tooltip(if dark { "Light mode" } else { "Dark mode" })
                        .on_click(move |_, _, cx| {
                            Theme::set_mode(if dark { Mode::Light } else { Mode::Dark }, cx);
                        }),
                    )
                    .when(!narrow, |this| {
                        this.child(
                            Button::new("top-start", "Get started")
                                .variant(ButtonVariant::Primary)
                                .size(ElementSize::Sm)
                                .href(REPOSITORY),
                        )
                    }),
            )
    }

    // ----- Components -----

    fn components(
        &mut self,
        selected: Option<SharedString>,
        mut demos: Vec<Demo>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        demos.sort_unstable_by(|a, b| alphabetical(a.title, b.title));
        let titles: Vec<&'static str> = demos.iter().map(|demo| demo.title).collect();
        let gallery = cx.weak_entity();
        let nav = self
            .nav
            .get_or_insert_with(|| {
                let titles = titles.clone();
                cx.new(|_| Nav { gallery, titles })
            })
            .clone();
        let index =
            selected.and_then(|title| demos.iter().position(|demo| demo.title == title.as_ref()));
        let main = match index {
            Some(index) => {
                Self::component_page(demos, index, &titles, &self.page_scroll, window, cx)
            }
            None => self.overview(demos, window, cx),
        };
        div()
            .flex()
            .size_full()
            .when(!is_narrow(window), |this| {
                let place = StyleRefinement::default().flex_none().w(NAV_WIDTH).h_full();
                // GPUI leaves the elements of a cached view out of what it
                // tells assistive technology, so the sidebar is only cached
                // without any.
                this.child(if window.is_a11y_active() {
                    let mut sidebar = div().child(nav);
                    sidebar.style().refine(&place);
                    sidebar.into_any_element()
                } else {
                    nav.cached(place).into_any_element()
                })
            })
            .child(main)
            .into_any_element()
    }

    /// Notes where a category's tiles are painted, each with whether it was
    /// built with its example.
    fn place_tiles(
        &self,
        tiles: Vec<(&'static str, bool)>,
    ) -> impl Fn(Vec<Bounds<Pixels>>, &mut Window, &mut App) + 'static {
        let (placed, scroll) = (self.tile_tops.clone(), self.overview_scroll.clone());
        move |bounds, window, _| {
            let (view, scroll_y) = (scroll.bounds(), scroll.offset().y);
            let mut placed = placed.borrow_mut();
            for (&(title, shown), bounds) in tiles.iter().zip(bounds) {
                placed.insert(title, (bounds.top(), scroll_y));
                if !shown && preview_in_view(bounds.top(), &view) {
                    window.request_animation_frame();
                }
            }
        }
    }

    fn overview(
        &self,
        demos: Vec<Demo>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let t = cx.tokens();
        let columns = tile_columns(window);
        let query = self.component_query.to_lowercase();
        let mut groups: Vec<(&'static str, Vec<Demo>)> =
            CATEGORIES.iter().map(|&name| (name, Vec::new())).collect();
        for demo in demos {
            if !demo.title.to_lowercase().contains(&query) {
                continue;
            }
            let name = category(demo.title);
            if let Some((_, group)) = groups.iter_mut().find(|(n, _)| *n == name) {
                group.push(demo);
            }
        }
        let sections = groups
            .into_iter()
            .filter(|(_, group)| !group.is_empty())
            .map(|(name, group)| {
                let placed = self.place_tiles(
                    group
                        .iter()
                        .map(|demo| (demo.title, demo.element.is_some()))
                        .collect(),
                );
                let tiles = group
                    .into_iter()
                    .map(|demo| {
                        let open = Self::go(Page::Components(Some(demo.title.into())), cx);
                        let shown = demo.element.is_some();
                        // Out of view, a tile is its link alone, for the
                        // keyboard, in the space the whole tile takes.
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .h(TILE_PREVIEW + px(t.space.s2 + t.text.supporting.line_height()))
                            .gap(px(t.space.s2))
                            .child(
                                div()
                                    .relative()
                                    .h(TILE_PREVIEW)
                                    .when_some(demo.element, |this, example| {
                                        this.rounded(px(t.radius.container))
                                            .bg(t.color.background_body.hsla())
                                            .overflow_hidden()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .p(px(t.space.s5))
                                            .child(div().max_w_full().child(example))
                                    })
                                    .child(preview_link(
                                        SharedString::from(format!("tile-{}", demo.title)),
                                        format!("Open {}", demo.title),
                                        &t,
                                        (self.overview_scroll.clone(), self.overview_glide.clone()),
                                        open,
                                    )),
                            )
                            .when(shown, |this| {
                                this.child(
                                    Text::new(demo.title)
                                        .role(TextRole::Supporting)
                                        .max_lines(1),
                                )
                            })
                    })
                    .collect::<Vec<_>>();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(t.space.s4))
                    .pt(px(t.space.s8))
                    .border_t(px(t.size.border_width))
                    .border_color(t.color.border.hsla())
                    .child(Heading::new(3, name))
                    .child(
                        div()
                            .grid()
                            .grid_cols(columns)
                            .gap(px(t.space.s4))
                            .on_children_prepainted(placed)
                            .children(tiles),
                    )
            })
            .collect::<Vec<_>>();
        div()
            .id("components-overview")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.overview_scroll)
            .contain_scroll_with(&self.overview_scroll, &self.overview_glide)
            .restrict_scroll_to_axis()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(t.space.s8))
                    .px(page_margin(window, &t))
                    .pb(px(t.space.s10))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .text_center()
                            .gap(px(t.space.s3))
                            .pt(px(t.space.s10))
                            .child(Heading::new(1, "Browse the library"))
                            .child(
                                Text::new(
                                    "Every component, with live examples for every variant, state and pattern.",
                                )
                                .color(TextColor::Secondary),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(t.space.s2))
                                    .pt(px(t.space.s2))
                                    .child(
                                        Button::new("overview-install", "Install the crate")
                                            .variant(ButtonVariant::Primary)
                                            .size(ElementSize::Sm)
                                            .href(REPOSITORY),
                                    )
                                    .child(
                                        Button::new("overview-astryx", "Astryx on GitHub")
                                            .size(ElementSize::Sm)
                                            .href("https://github.com/meta/astryx"),
                                    ),
                            ),
                    )
                    .children(sections),
            )
            .show_scrollbar(&self.overview_scroll)
            .into_any_element()
    }

    fn component_page(
        demos: Vec<Demo>,
        index: usize,
        order: &[&'static str],
        scroll: &ScrollHandle,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let t = cx.tokens();
        let Some(demo) = demos.into_iter().nth(index) else {
            return div().into_any_element();
        };
        let position = order
            .iter()
            .position(|title| *title == demo.title)
            .unwrap_or(0);
        let neighbor =
            |label: &'static str, title: Option<&&'static str>, cx: &mut Context<'_, Self>| {
                title.map(|&title| {
                    ClickableCard::new(SharedString::from(format!("{label}-{title}")), title)
                        .on_click(Self::go(Page::Components(Some(title.into())), cx))
                        .flex_1()
                        .child(
                            Text::new(label)
                                .role(TextRole::Supporting)
                                .color(TextColor::Secondary),
                        )
                        .child(Heading::new(5, title))
                })
            };
        let previous = neighbor(
            "Previous",
            position.checked_sub(1).and_then(|i| order.get(i)),
            cx,
        );
        let next = neighbor("Next", order.get(position + 1), cx);
        let code = SharedString::from(usage(demo.title));
        div()
            .id(SharedString::from(format!("component-{}", demo.title)))
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(scroll)
            .contain_scroll(scroll)
            .restrict_scroll_to_axis()
            .child(
                div()
                    .flex()
                    .justify_center()
                    .px(page_margin(window, &t))
                    .py(px(t.space.s10))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(t.space.s6))
                            .w_full()
                            .max_w(px(900.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(t.space.s1))
                                    .child(Heading::new(1, demo.title))
                                    .child(
                                        Text::new(format!(
                                            "gpui-asterism · {}",
                                            category(demo.title)
                                        ))
                                        .role(TextRole::Supporting)
                                        .color(TextColor::Secondary),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .min_h(px(360.0))
                                    .p(px(t.space.s8))
                                    .rounded(px(t.radius.container))
                                    .bg(t.color.background_body.hsla())
                                    .child(div().max_w_full().children(demo.element)),
                            )
                            .child(Heading::new(2, "Usage"))
                            .child(Text::new(demo.description))
                            .child(
                                CodeBlock::new("usage", code)
                                    .language("rust")
                                    .width(relative(1.0)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(t.space.s4))
                                    .pt(px(t.space.s4))
                                    .children(previous)
                                    .when(position == 0, |this| this.child(div().flex_1()))
                                    .children(next),
                            ),
                    ),
            )
            .show_scrollbar(scroll)
            .into_any_element()
    }

    // ----- Templates -----

    fn templates_index(&mut self, window: &Window, cx: &mut Context<'_, Self>) -> AnyElement {
        let t = cx.tokens();
        let filter = self.template_filter;
        let mut filters = Vec::new();
        for name in std::iter::once("All").chain(Template::ALL.iter().map(|t| t.category())) {
            filters.push(
                Button::new(SharedString::from(format!("template-filter-{name}")), name)
                    .variant(ButtonVariant::Ghost)
                    .size(ElementSize::Sm)
                    .selected(filter == name)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.template_filter = name;
                        cx.notify();
                    })),
            );
        }
        let mut cards = Vec::new();
        for template in Template::ALL {
            if filter != "All" && template.category() != filter {
                continue;
            }
            let (x, y) = template.thumbnail_offset();
            let open = Self::go(Page::Templates(Some(template)), cx);
            cards.push(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap(px(t.space.s1))
                    .child(
                        div()
                            .relative()
                            .h(px(300.0))
                            .mb(px(t.space.s2))
                            .rounded(px(t.radius.container))
                            .border(px(t.size.border_width))
                            .border_color(t.color.border.hsla())
                            .bg(t.color.background_body.hsla())
                            .overflow_hidden()
                            .child(
                                div()
                                    .absolute()
                                    .left(px(x))
                                    .top(px(y))
                                    .w(px(1100.0))
                                    .h(px(720.0))
                                    .child(self.template(template, false, cx)),
                            )
                            .child(preview_link(
                                SharedString::from(format!("template-card-{}", template.slug())),
                                format!("Open the {} template", template.name()),
                                &t,
                                (self.templates_scroll.clone(), self.templates_glide.clone()),
                                open,
                            )),
                    )
                    .child(Text::new(template.name()).role(TextRole::Label))
                    .child(
                        Text::new(template.description())
                            .role(TextRole::Supporting)
                            .color(TextColor::Secondary),
                    ),
            );
        }
        div()
            .id("page-templates")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.templates_scroll)
            .contain_scroll_with(&self.templates_scroll, &self.templates_glide)
            .restrict_scroll_to_axis()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(t.space.s3))
                    .px(px(t.space.s6))
                    .py(px(t.space.s10))
                    .child(Heading::new(1, "Templates"))
                    .child(
                        Text::new("Ready-to-use page templates to kickstart your project.")
                            .color(TextColor::Secondary),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_center()
                            .gap(px(t.space.s1))
                            .pt(px(t.space.s3))
                            .children(filters),
                    )
                    .child(
                        div()
                            .grid()
                            .grid_cols(tile_columns(window))
                            .gap(px(t.space.s5))
                            .w_full()
                            .max_w(px(1200.0))
                            .pt(px(t.space.s5))
                            .children(cards),
                    ),
            )
            .show_scrollbar(&self.templates_scroll)
            .into_any_element()
    }

    fn template_page(
        &mut self,
        template: Template,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let t = cx.tokens();
        let back = Self::go(Page::Templates(None), cx);
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(t.space.s2))
                    .px(px(t.space.s4))
                    .py(px(t.space.s2))
                    .border_t(px(t.size.border_width))
                    .border_b(px(t.size.border_width))
                    .border_color(t.color.border.hsla())
                    .child(
                        Button::new("template-back", "← Templates")
                            .variant(ButtonVariant::Ghost)
                            .size(ElementSize::Sm)
                            .on_click(back),
                    )
                    .child(Text::new("/").color(TextColor::Secondary))
                    .child(Text::new(template.name()).role(TextRole::Label))
                    .child(div().flex_1())
                    .when(!is_narrow(window), |this| {
                        this.child(
                            Text::new(template.description())
                                .role(TextRole::Supporting)
                                .color(TextColor::Secondary),
                        )
                    }),
            )
            .child(div().flex().flex_1().min_h_0().child(self.template(
                template,
                is_narrow(window),
                cx,
            )))
            .into_any_element()
    }
}
