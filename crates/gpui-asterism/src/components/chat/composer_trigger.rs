//! The menus a character opens in a composer's input, as Astryx's
//! `ChatComposerTrigger` and `useTriggerMenu`.

use std::rc::Rc;

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ElementId, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, Pixels, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Task, Window,
    base::{POPUP_PRIORITY, TestSupportExt as _, layer_priority},
    canvas, deferred, div, point,
    prelude::FluentBuilder as _,
    px,
};

use super::{
    ChatComposerToken,
    composer_draft::{Query, TriggerRule},
};
use crate::{
    AsterismStyled as _,
    components::{
        PopoverAlignment, PopoverPlacement, drop_shadows, padding_box,
        popover::{LayerGeometry, place, toward},
        scroll_chain::ContainScroll as _,
        search_source::{SearchSource, SearchableItem},
        tooltip::entrance,
        wrapped_text::wrapped_content,
    },
    fade,
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// The narrowest a menu is, and the tallest before it scrolls (Astryx's
/// `useTriggerMenu`).
const MIN_WIDTH: f32 = 180.0;
const MAX_HEIGHT: f32 = 240.0;

type Select = Rc<dyn Fn(&SearchableItem) -> ChatComposerInsert>;
type RenderItem = Rc<dyn Fn(&SearchableItem, &mut Window, &mut App) -> AnyElement>;
type Deserialize = Rc<dyn Fn(&str) -> Option<ChatComposerToken>>;
type RenderEmpty = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// What choosing an item of a [`ChatComposerTrigger`] puts in the input.
#[derive(Clone)]
pub enum ChatComposerInsert {
    Text(SharedString),
    Token(ChatComposerToken),
}

impl From<&'static str> for ChatComposerInsert {
    fn from(text: &'static str) -> Self {
        Self::Text(text.into())
    }
}

impl From<String> for ChatComposerInsert {
    fn from(text: String) -> Self {
        Self::Text(text.into())
    }
}

impl From<SharedString> for ChatComposerInsert {
    fn from(text: SharedString) -> Self {
        Self::Text(text)
    }
}

impl From<ChatComposerToken> for ChatComposerInsert {
    fn from(token: ChatComposerToken) -> Self {
        Self::Token(token)
    }
}

/// A character that opens a menu of suggestions while a message is written:
/// people for `@`, commands for `/`.
///
/// The menu opens where the character starts the text or follows a space,
/// and finds what is typed after it. The arrow keys move through it, Enter
/// and Tab choose, and Escape closes it for as long as that word goes on.
///
/// ```no_run
/// # use gpui_asterism::*;
/// let people = [
///     SearchableItem::new("ada", "Ada Lovelace"),
///     SearchableItem::new("grace", "Grace Hopper"),
/// ];
/// ChatComposerTrigger::new('@', people, |person| {
///     ChatComposerToken::new(format!("@{}", person.id()), person.label().clone())
/// });
/// ```
#[derive(Clone)]
pub struct ChatComposerTrigger {
    character: char,
    pub(super) source: SearchSource,
    on_select: Select,
    render_item: Option<RenderItem>,
    deserialize: Option<Deserialize>,
    empty_search_text: Option<RenderEmpty>,
    loading_text: Option<SharedString>,
    menu_label: Option<SharedString>,
    multi_word_query: bool,
}

impl ChatComposerTrigger {
    /// Suggests the items of `source` after `character`. `on_select` makes
    /// what replaces the query when one is chosen: text, or a
    /// [`ChatComposerToken`].
    pub fn new<I: Into<ChatComposerInsert>>(
        character: char,
        source: impl Into<SearchSource>,
        on_select: impl Fn(&SearchableItem) -> I + 'static,
    ) -> Self {
        Self {
            character,
            source: source.into(),
            on_select: Rc::new(move |item| on_select(item).into()),
            render_item: None,
            deserialize: None,
            empty_search_text: None,
            loading_text: None,
            menu_label: None,
            multi_word_query: false,
        }
    }

    /// Draws an item of the menu, in place of its label.
    #[must_use]
    pub fn render_item<E: IntoElement>(
        mut self,
        render: impl Fn(&SearchableItem, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render_item = Some(Rc::new(move |item, window, cx| {
            render(item, window, cx).into_any_element()
        }));
        self
    }

    /// Makes the token a word of the input's value stands for, when the
    /// value is set from outside: a draft, or a message to edit. A token
    /// with a value other than the word is not used.
    #[must_use]
    pub fn deserialize(
        mut self,
        parse: impl Fn(&str) -> Option<ChatComposerToken> + 'static,
    ) -> Self {
        self.deserialize = Some(Rc::new(parse));
        self
    }

    /// Shown when nothing matches; "No results" by default, translated.
    #[must_use]
    pub fn empty_search_text<E: IntoElement>(
        mut self,
        render: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.empty_search_text = Some(Rc::new(move |window, cx| {
            render(window, cx).into_any_element()
        }));
        self
    }

    /// Shown while a search runs; "Searching…" by default, translated.
    #[must_use]
    pub fn loading_text(mut self, text: impl Into<SharedString>) -> Self {
        self.loading_text = Some(text.into());
        self
    }

    /// The menu's accessible name; "Suggestions" by default, translated.
    #[must_use]
    pub fn menu_label(mut self, label: impl Into<SharedString>) -> Self {
        self.menu_label = Some(label.into());
        self
    }

    /// Lets a query go on past spaces, up to the end of the line or 64
    /// characters, for names of several words. When nothing matches, the
    /// menu hides unless it has an
    /// [`empty_search_text`](Self::empty_search_text).
    #[must_use]
    pub fn multi_word_query(mut self, multi_word: bool) -> Self {
        self.multi_word_query = multi_word;
        self
    }

    pub(super) fn rule(&self) -> TriggerRule {
        TriggerRule {
            character: self.character,
            multi_word: self.multi_word_query,
        }
    }

    pub(super) fn select(&self, item: &SearchableItem) -> ChatComposerInsert {
        (self.on_select)(item)
    }

    pub(super) fn parse(&self, word: &str) -> Option<ChatComposerToken> {
        self.deserialize.as_ref().and_then(|parse| parse(word))
    }

    /// What the menu says while a search runs.
    pub(super) fn searching(&self, cx: &App) -> SharedString {
        self.loading_text
            .clone()
            .unwrap_or_else(|| translate(cx, "@astryx.chatTriggerMenu.searching", &[]))
    }

    /// Whether finding nothing hides the menu: text that only looks like a
    /// query of several words is not covered by an empty list.
    fn hides_when_empty(&self) -> bool {
        self.multi_word_query && self.empty_search_text.is_none()
    }
}

/// An open query and what was found for it.
pub(super) struct Menu {
    pub(super) query: Query,
    /// In the order they are listed.
    pub(super) items: Vec<SearchableItem>,
    pub(super) highlighted: usize,
    pub(super) loading: bool,
    /// Whether it does not show, because nothing matched. It stays hidden
    /// while the next search runs.
    hidden: bool,
    /// Whether to scroll to the highlighted item once it is placed.
    reveal: bool,
    /// The search that runs, dropped to cancel it.
    pub(super) pending: Option<Task<()>>,
    scroll: ScrollHandle,
}

impl Menu {
    pub(super) fn new(query: Query) -> Self {
        Self {
            query,
            items: Vec::new(),
            highlighted: 0,
            loading: false,
            hidden: false,
            reveal: false,
            pending: None,
            scroll: ScrollHandle::new(),
        }
    }

    pub(super) fn shown(&self) -> bool {
        !self.hidden
    }

    pub(super) fn answer(&mut self, items: Vec<SearchableItem>, trigger: &ChatComposerTrigger) {
        self.hidden = items.is_empty() && trigger.hides_when_empty();
        self.items = crate::components::command_palette::grouped(items)
            .into_iter()
            .flat_map(|(_, items)| items)
            .collect();
        self.highlighted = 0;
        self.loading = false;
        self.scroll.set_offset(point(px(0.0), px(0.0)));
    }

    /// The item Enter chooses. One still being searched for is not there to
    /// choose.
    pub(super) fn choice(&self) -> Option<&SearchableItem> {
        if self.loading {
            return None;
        }
        self.items.get(self.highlighted)
    }

    /// Moves the highlight, around at the ends.
    pub(super) fn step(&mut self, forward: bool) {
        let count = self.items.len();
        if self.loading || count == 0 {
            return;
        }
        self.highlighted = if forward {
            (self.highlighted + 1) % count
        } else {
            (self.highlighted + count - 1) % count
        };
        self.reveal = true;
    }

    /// Moves the highlight to the item under the pointer, which is in view.
    pub(super) fn hover(&mut self, ix: usize) -> bool {
        self.reveal = false;
        std::mem::replace(&mut self.highlighted, ix) != ix
    }

    /// Takes the request to scroll to the highlighted item.
    pub(super) fn take_reveal(&mut self) -> bool {
        std::mem::take(&mut self.reveal)
    }
}

/// What one frame of a menu is drawn from.
pub(super) struct MenuView {
    pub(super) id: ElementId,
    pub(super) trigger: ChatComposerTrigger,
    pub(super) items: Vec<SearchableItem>,
    pub(super) highlighted: usize,
    pub(super) loading: bool,
    pub(super) reveal: bool,
    pub(super) scroll: ScrollHandle,
    /// Where its trigger's character ends, in the window.
    pub(super) caret: Bounds<Pixels>,
    pub(super) on_select: Rc<dyn Fn(usize, &mut Window, &mut App)>,
    pub(super) on_hover: Rc<dyn Fn(usize, &mut Window, &mut App)>,
    pub(super) on_press_out: Rc<dyn Fn(&gpui::MouseDownEvent, &mut Window, &mut App)>,
}

impl MenuView {
    pub(super) fn new(
        id: ElementId,
        menu: &mut Menu,
        trigger: ChatComposerTrigger,
        caret: Bounds<Pixels>,
    ) -> Self {
        Self {
            id,
            trigger,
            items: menu.items.clone(),
            highlighted: menu.highlighted,
            loading: menu.loading,
            reveal: menu.take_reveal(),
            scroll: menu.scroll.clone(),
            caret,
            on_select: Rc::new(|_, _, _| {}),
            on_hover: Rc::new(|_, _, _| {}),
            on_press_out: Rc::new(|_, _, _| {}),
        }
    }

    fn message(&self, text: AnyElement, cx: &App) -> AnyElement {
        let t = cx.tokens();
        div()
            .p(px(t.space.s3))
            .text_center()
            .type_style(&t.text.supporting)
            .text_color(t.color.text_secondary.hsla())
            .child(wrapped_content(text))
            .into_any_element()
    }

    fn row(&self, ix: usize, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.tokens();
        let item = &self.items[ix];
        let highlighted = ix == self.highlighted;
        let content = match &self.trigger.render_item {
            Some(render) => render(item, window, cx),
            None => div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(item.label.clone())
                .into_any_element(),
        };
        let (select, hover) = (self.on_select.clone(), self.on_hover.clone());
        let scroll = self.scroll.clone();
        div()
            .id((self.id.clone(), item.id.clone()))
            .test_support()
            .role(Role::ListBoxOption)
            .aria_label(item.label.clone())
            .aria_selected(highlighted)
            .relative()
            .flex()
            .items_center()
            .w_full()
            .p(px(t.space.s2))
            .rounded(px(t.radius.element))
            .cursor_pointer()
            .type_style(&t.text.body)
            .text_color(t.color.text_primary.hsla())
            .when(highlighted, |this| this.bg(t.color.overlay_hover.hsla()))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                // The press chooses without taking focus from the text.
                window.prevent_default();
                cx.stop_propagation();
                select(ix, window, cx);
            })
            .on_mouse_move(move |_, window, cx| hover(ix, window, cx))
            .child(content)
            .when(highlighted && self.reveal, |this| {
                this.child(
                    canvas(
                        move |row, window, _| reveal(&scroll, row, window),
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
            })
            .into_any_element()
    }

    /// The rows, each group of them under its heading.
    fn rows(&self, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
        let t = cx.tokens();
        let mut out = Vec::new();
        let mut at = 0;
        while at < self.items.len() {
            let group = self.items[at].group.clone();
            let end = self.items[at..]
                .iter()
                .position(|item| item.group != group)
                .map_or(self.items.len(), |len| at + len);
            let rows: Vec<_> = (at..end).map(|ix| self.row(ix, window, cx)).collect();
            at = end;
            let Some(heading) = group else {
                out.extend(rows);
                continue;
            };
            out.push(
                div()
                    .id((self.id.clone(), format!("group-{heading}")))
                    .role(Role::Group)
                    .aria_label(heading.clone())
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .px(px(t.space.s2))
                            .pt(px(t.space.s2))
                            .pb(px(t.space.s1))
                            .type_style(&t.text.supporting)
                            .text_color(t.color.text_secondary.hsla())
                            .child(heading),
                    )
                    .children(rows)
                    .into_any_element(),
            );
        }
        out
    }

    /// The menu over the page, above its trigger's character.
    pub(super) fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.tokens();
        let gap = t.space.s1;
        let geometry = window.use_keyed_state((self.id.clone(), "layer-geometry"), cx, |_, _| {
            LayerGeometry::default()
        });
        geometry.update(cx, |geometry, _| geometry.trigger = Some(self.caret));
        let placed = place(
            &self.id,
            PopoverPlacement::Above,
            PopoverAlignment::Start,
            gap,
            window,
            cx,
        );
        let entering = entrance(self.id.clone(), true, gap, window, cx);
        let toward = toward(placed.side, cx);
        // It cannot be placed before its size is known, a frame later.
        let opacity = if placed.boundary.is_some() {
            entering.opacity
        } else {
            0.0
        };
        let origin = placed
            .boundary
            .map_or(self.caret.origin, |bounds| bounds.origin);

        let rows = if self.loading {
            vec![self.message(self.trigger.searching(cx).into_any_element(), cx)]
        } else if self.items.is_empty() {
            let text = match &self.trigger.empty_search_text {
                Some(render) => render(window, cx),
                None => translate(cx, "@astryx.chatTriggerMenu.noResults", &[]).into_any_element(),
            };
            vec![self.message(text, cx)]
        } else {
            self.rows(window, cx)
        };

        let label = self.trigger.menu_label.clone();
        let label =
            label.unwrap_or_else(|| translate(cx, "@astryx.chatTriggerMenu.suggestions", &[]));
        let radius = t.radius.container;
        // Astryx keeps a layer `--spacing-4` from the window's edges.
        let room = window.viewport_size() - gpui::size(px(2.0 * t.space.s4), px(2.0 * t.space.s4));
        let list = div()
            .id((self.id.clone(), "options"))
            .role(Role::ListBox)
            .aria_label(label)
            .flex()
            .flex_col()
            .p(px(t.space.s1))
            .min_w(px(MIN_WIDTH))
            .max_h(px(MAX_HEIGHT).min(room.height))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .contain_scroll(&self.scroll)
            .children(rows);
        let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
            .into_iter()
            .partition(|shadow| shadow.inset);
        let press_out = self.on_press_out;
        let surface = div()
            .id((self.id.clone(), "surface"))
            .occlude()
            .relative()
            .left(px(toward.0 * entering.step))
            .top(px(toward.1 * entering.step))
            .when(opacity < 1.0, |this| this.opacity(opacity))
            .flex()
            .flex_col()
            .rounded(px(radius))
            .bg(t.color.background_popover.hsla())
            .font_stack(cx.theme().body_font())
            .max_w(room.width)
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_mouse_down_out(move |event, window, cx| press_out(event, window, cx))
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, [radius; 4], 0.0))
            })
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(0.0, [radius; 4]).shadow(inset))
            })
            .child(fade::publish_backdrop(t.color.background_popover, list, cx))
            .child(placed.measure_layer());
        let surface = scope(scoped_tokens(&t, Component::Popover, &[], cx), surface);
        // `anchored` and GPUI Kit's `Positioner` round to whole pixels, which
        // shows beside a line of text; `place` has kept it in the window.
        let mut surface = surface.into_any_element();
        let layer = canvas(
            move |_, window, cx| {
                let space = gpui::size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
                surface.prepaint_as_root(origin, space, window, cx);
                surface
            },
            |_, mut surface, window, cx| surface.paint(window, cx),
        )
        .absolute();
        deferred(layer)
            .with_priority(layer_priority(POPUP_PRIORITY))
            .into_any_element()
    }
}

/// Scrolls just enough to show the row drawn at `row`.
fn reveal(scroll: &ScrollHandle, row: Bounds<Pixels>, window: &Window) {
    let view = scroll.bounds();
    let by = if row.top() < view.top() {
        view.top() - row.top()
    } else if row.bottom() > view.bottom() {
        view.bottom() - row.bottom()
    } else {
        return;
    };
    let offset = scroll.offset();
    scroll.set_offset(point(offset.x, offset.y + by));
    // `refresh` is ignored while the window draws.
    window.request_animation_frame();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trigger() -> ChatComposerTrigger {
        ChatComposerTrigger::new('@', [SearchableItem::new("ada", "Ada")], |item| {
            ChatComposerToken::new(format!("@{}", item.id()), item.label().clone())
        })
    }

    fn menu() -> Menu {
        Menu::new(Query {
            trigger: 0,
            character: '@',
            start: 0,
            text: String::new(),
        })
    }

    #[test]
    fn builder_sets_each_option() {
        let plain = trigger();
        assert_eq!(plain.rule().character, '@');
        assert!(!plain.rule().multi_word && !plain.hides_when_empty());
        assert!(plain.parse("@ada").is_none());
        let full = trigger()
            .render_item(|item, _, _| item.label().clone())
            .deserialize(|word| Some(ChatComposerToken::new(word.to_owned(), "Ada")))
            .loading_text("Looking")
            .menu_label("People")
            .multi_word_query(true);
        assert!(full.render_item.is_some() && full.rule().multi_word);
        assert_eq!(full.loading_text.as_deref(), Some("Looking"));
        assert_eq!(full.menu_label.as_deref(), Some("People"));
        assert!(full.parse("@ada").is_some());
        assert!(full.hides_when_empty());
        assert!(!full.empty_search_text(|_, _| "Nobody").hides_when_empty());
    }

    #[test]
    fn an_item_becomes_text_or_a_token() {
        let item = SearchableItem::new("ada", "Ada");
        let ChatComposerInsert::Token(token) = trigger().select(&item) else {
            panic!("a token");
        };
        assert_eq!(token.value().as_ref(), "@ada");
        let command = ChatComposerTrigger::new('/', [], |item| format!("/{} ", item.id()));
        let ChatComposerInsert::Text(text) = command.select(&item) else {
            panic!("text");
        };
        assert_eq!(text.as_ref(), "/ada ");
    }

    #[test]
    fn the_highlight_goes_around() {
        let mut menu = menu();
        menu.step(true);
        assert!(menu.choice().is_none());
        let items = ["a", "b", "c"].map(|id| SearchableItem::new(id, id));
        menu.answer(items.to_vec(), &trigger());
        menu.step(false);
        assert_eq!(menu.highlighted, 2);
        assert!(menu.take_reveal() && !menu.take_reveal());
        menu.step(true);
        assert_eq!(menu.highlighted, 0);
        assert!(menu.hover(1) && !menu.hover(1) && !menu.take_reveal());
        assert_eq!(menu.choice().map(|item| item.id.as_ref()), Some("b"));
        menu.loading = true;
        assert!(menu.choice().is_none());
    }

    #[test]
    fn items_are_kept_in_the_order_their_groups_list_them() {
        let mut menu = menu();
        let items = [
            SearchableItem::new("a", "A").group("One"),
            SearchableItem::new("b", "B").group("Two"),
            SearchableItem::new("c", "C").group("One"),
            SearchableItem::new("d", "D"),
        ];
        menu.answer(items.to_vec(), &trigger());
        let ids: Vec<_> = menu.items.iter().map(|item| item.id.as_ref()).collect();
        assert_eq!(ids, ["a", "c", "b", "d"]);
    }

    #[test]
    fn a_query_of_several_words_hides_when_nothing_matches() {
        let mut menu = menu();
        menu.answer(Vec::new(), &trigger());
        assert!(menu.shown());
        menu.answer(Vec::new(), &trigger().multi_word_query(true));
        assert!(!menu.shown());
    }
}
