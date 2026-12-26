//! Astryx's `Tokenizer`: a field that searches a source as you type and
//! holds each item picked as a token.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Corners, Element, ElementId, Entity, FocusHandle,
    Focusable as _, FontWeight, GlobalElementId, InspectorElementId, InteractiveElement as _,
    IntoElement, LayoutId, MouseButton, ParentElement as _, Pixels, RenderOnce, Role, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Style, Styled as _, Window,
    base::{
        POPUP_PRIORITY,
        input::{Backspace, Input, InputState},
        layer_priority,
    },
    canvas, deferred, fill, font, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _,
    px, size,
};

use crate::mirror::{Div, div, is_rtl, layered, turned};

use super::{
    EnterKeyHint, FieldStatusVariant, GROUP_DISABLED_OPACITY, GroupMember, PopoverAlignment,
    PopoverPlacement, Spinner, SpinnerSize, Token, astryx_values,
    chrome_line::ChromeLine,
    copied::announcement,
    field::{LabelPress, clear_button},
    focus::{FocusChangeHandler, hover_group, is_focus_visible, watch_focus},
    icon::{Glyph, icon},
    overflow_list::fit_line,
    popover::place,
    scroll_chain::ContainScroll as _,
    search_list::{
        Choices, OpenChange, Pick, RenderItem, SearchList, SearchPopup, SearchProps, plain_text,
    },
    search_source::{SearchSource, SearchableItem},
    text_field::{
        ChangeHandler, EditorSlot, EngineConfig, FieldFrame, FieldProps, Handlers, Sync,
        TextEntryTraits, control_type, editor_style, input_box, shared_field_setters, start_icon,
    },
    themed_padding_block, themed_padding_inline,
    wrapped_text::exact_line,
};
use crate::{
    AsterismStyled as _,
    fade::Fade,
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The narrowest an empty field's text gets (`styles.input` in
/// `BaseTypeahead.tsx`).
const MIN_EMPTY_WIDTH: f32 = 60.0;
/// The narrowest a text after tokens gets before it goes to its own row.
const MIN_TEXT_WIDTH: f32 = 40.0;
/// The room of the caret in an empty text after tokens (`INPUT_CARET_ROOM`).
const CARET_ROOM: f32 = 2.0;
/// Astryx's disabled opacity of a field.
pub(super) const DISABLED_OPACITY: f32 = 0.5;

/// What a [`Tokenizer`] shows of tokens that do not fit on one line, as
/// Astryx's `tokenOverflowBehavior`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TokenizerOverflowBehavior {
    /// All of them, on as many lines as they take.
    #[default]
    None,
    /// One line, ended by "+3 more", until the field takes focus; then all of
    /// them, which moves what is below the field.
    UnfocusedInline,
    /// The same line, but the focused field lies over what is below it.
    UnfocusedLayer,
}

astryx_values!(TokenizerOverflowBehavior {
    None => "none",
    UnfocusedInline => "unfocusedInline",
    UnfocusedLayer => "unfocusedLayer",
});

/// What a person did to the items of a [`Tokenizer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenizerChangeKind {
    /// Picked an item the source found.
    Add,
    /// Picked the text typed itself ([`Tokenizer::has_create`]).
    Create,
    /// Removed an item, or all of them at once.
    Remove,
}

/// What [`Tokenizer::on_change`] reports.
#[derive(Clone, Debug, PartialEq)]
pub struct TokenizerChange {
    /// The items the field is to hold next.
    pub items: Vec<SearchableItem>,
    /// The item added or removed; the last of them where all are removed.
    pub item: SearchableItem,
    pub kind: TokenizerChangeKind,
}

type TokenizerHandler = Rc<dyn Fn(&TokenizerChange, &mut Window, &mut App)>;
/// Removes the token it was given for.
type RemoveToken = Rc<dyn Fn(&mut Window, &mut App)>;
type RenderToken = Rc<dyn Fn(&SearchableItem, RemoveToken, &mut Window, &mut App) -> AnyElement>;

/// A field that holds several items, each found as you type, as Astryx's
/// `Tokenizer`: the items picked are tokens before the text, and the results
/// a list under the field, without those it holds already.
///
/// The value is controlled: [`on_change`](Self::on_change) reports the items
/// after each change, and what changed; store them and pass them back through
/// [`value`](Self::value). Up, Down, Home and End move through the results,
/// Enter or a click picks one and Escape closes them. Backspace in an empty
/// text removes the last item. In an [`InputGroup`](crate::InputGroup) it
/// takes its place in the row, on one line that scrolls.
///
/// ```no_run
/// # use gpui_asterism::*;
/// let people = [
///     SearchableItem::new("ada", "Ada Lovelace"),
///     SearchableItem::new("grace", "Grace Hopper"),
/// ];
/// Tokenizer::new("reviewers", "Reviewers", people.clone())
///     .value([people[0].clone()])
///     .placeholder("Search people")
///     .on_change(|change, _, _| println!("{:?}", change.items));
/// ```
#[derive(IntoElement)]
pub struct Tokenizer {
    field: FieldProps,
    source: SearchSource,
    value: Vec<SearchableItem>,
    on_change: Option<TokenizerHandler>,
    render_item: Option<RenderItem>,
    render_token: Option<RenderToken>,
    empty_search_text: Option<AnyElement>,
    max_entries: Option<usize>,
    entries_on_focus: bool,
    max_menu_items: usize,
    menu_width: Option<Pixels>,
    min_query_length: usize,
    debounce: Duration,
    has_clear: bool,
    has_create: bool,
    overflow: TokenizerOverflowBehavior,
    start_icon: Option<AnyElement>,
    start_glyph: Option<Glyph>,
    end_content: Option<AnyElement>,
    status_variant: FieldStatusVariant,
    disabled_message: Option<SharedString>,
    on_change_query: Option<ChangeHandler>,
    on_open_change: Option<OpenChange>,
    on_focus: Option<FocusChangeHandler>,
    on_blur: Option<FocusChangeHandler>,
    /// What a field that composes this one gives it: which items a person
    /// can remove, what is said once all of those are, and the text it
    /// opens with.
    removable: Option<Removable>,
    cleared_message: Option<SharedString>,
    opening_query: SharedString,
    text_focus: Option<Rc<RefCell<Option<FocusHandle>>>>,
}

type Removable = Rc<dyn Fn(&SearchableItem) -> bool>;

impl Tokenizer {
    /// A field that finds the items of `source`; `label` is shown above it
    /// and names it.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        source: impl Into<SearchSource>,
    ) -> Self {
        Self {
            field: FieldProps::new(id.into(), label.into()),
            source: source.into(),
            value: Vec::new(),
            on_change: None,
            render_item: None,
            render_token: None,
            empty_search_text: None,
            max_entries: None,
            entries_on_focus: false,
            max_menu_items: 10,
            menu_width: None,
            min_query_length: 1,
            debounce: Duration::from_millis(150),
            has_clear: false,
            has_create: false,
            overflow: TokenizerOverflowBehavior::default(),
            start_icon: None,
            start_glyph: None,
            end_content: None,
            status_variant: FieldStatusVariant::default(),
            disabled_message: None,
            on_change_query: None,
            on_open_change: None,
            on_focus: None,
            on_blur: None,
            removable: None,
            cleared_message: None,
            opening_query: SharedString::default(),
            text_focus: None,
        }
    }

    /// Lets a person remove only the items `removable` says so of, and says
    /// `cleared` once the button that removes them all did.
    #[must_use]
    pub(super) fn removable(
        mut self,
        removable: impl Fn(&SearchableItem) -> bool + 'static,
        cleared: SharedString,
    ) -> Self {
        self.removable = Some(Rc::new(removable));
        self.cleared_message = Some(cleared);
        self
    }

    /// The text it opens with, which it searches once it has focus.
    #[must_use]
    pub(super) fn opening_query(mut self, query: SharedString) -> Self {
        self.opening_query = query;
        self
    }

    /// Keeps in `slot` what focuses the text.
    #[must_use]
    pub(super) fn text_focus(mut self, slot: Rc<RefCell<Option<FocusHandle>>>) -> Self {
        self.text_focus = Some(slot);
        self
    }

    /// The items it holds, each with an id of its own.
    #[must_use]
    pub fn value(mut self, items: impl IntoIterator<Item = SearchableItem>) -> Self {
        self.value = items.into_iter().collect();
        self
    }

    /// Called with the next items, and what changed, as one is picked or
    /// removed.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&TokenizerChange, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Draws an item of the list, in place of its label: a
    /// [`TypeaheadItem`](crate::TypeaheadItem) with an icon or a description,
    /// or your own.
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

    /// Draws an item the field holds, in place of its [`Token`]. The second
    /// argument removes it: call it from your token's remove button.
    #[must_use]
    pub fn render_token<E: IntoElement>(
        mut self,
        render: impl Fn(&SearchableItem, Rc<dyn Fn(&mut Window, &mut App)>, &mut Window, &mut App) -> E
        + 'static,
    ) -> Self {
        self.render_token = Some(Rc::new(move |item, remove, window, cx| {
            render(item, remove, window, cx).into_any_element()
        }));
        self
    }

    /// The most items it takes. It searches nothing once it holds them.
    #[must_use]
    pub fn max_entries(mut self, max: usize) -> Self {
        self.max_entries = Some(max);
        self
    }

    /// Shown when nothing matches; "No results found" by default,
    /// translated.
    #[must_use]
    pub fn empty_search_text(mut self, content: impl IntoElement) -> Self {
        self.empty_search_text = Some(content.into_any_element());
        self
    }

    /// Lists what the source finds for `""` as the field takes focus, before
    /// anything is typed. The list then stays open for another pick.
    #[must_use]
    pub fn has_entries_on_focus(mut self, entries_on_focus: bool) -> Self {
        self.entries_on_focus = entries_on_focus;
        self
    }

    /// The most items the list shows, 10 by default.
    #[must_use]
    pub fn max_menu_items(mut self, max: usize) -> Self {
        self.max_menu_items = max;
        self
    }

    /// How wide the list is, no less than the field. By default it is as wide
    /// as its items.
    #[must_use]
    pub fn menu_width(mut self, width: Pixels) -> Self {
        self.menu_width = Some(width);
        self
    }

    /// How many characters it takes to search, 1 by default: for a source
    /// one or two characters match too much of.
    #[must_use]
    pub fn min_query_length(mut self, length: usize) -> Self {
        self.min_query_length = length;
        self
    }

    /// How long typing has to pause before a search, 150 milliseconds by
    /// default. A fixed list needs none.
    #[must_use]
    pub fn debounce(mut self, debounce: Duration) -> Self {
        self.debounce = debounce;
        self
    }

    /// Shows a button that removes all items.
    #[must_use]
    pub fn has_clear(mut self, has_clear: bool) -> Self {
        self.has_clear = has_clear;
        self
    }

    /// Offers the text typed as an item of its own, in a row after the
    /// results, unless an item of that name is found or held already. Its id
    /// and its label are the text.
    #[must_use]
    pub fn has_create(mut self, has_create: bool) -> Self {
        self.has_create = has_create;
        self
    }

    /// What shows of tokens that do not fit on one line.
    #[must_use]
    pub fn token_overflow_behavior(mut self, overflow: TokenizerOverflowBehavior) -> Self {
        self.overflow = overflow;
        self
    }

    /// An icon before the tokens, in the secondary icon color at Astryx's
    /// `sm` icon size (1rem).
    #[must_use]
    pub fn start_icon(mut self, icon: impl IntoElement) -> Self {
        self.start_icon = Some(icon.into_any_element());
        self.start_glyph = None;
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn start_icon_named(mut self, name: &str) -> Self {
        self.start_glyph = Glyph::by_name(name);
        self.start_icon = None;
        self
    }

    /// Drawn at the end of the first line, before the clear button: a count,
    /// a button.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    /// How the [`status`](Self::status) message shows: attached under the
    /// field (the default), in its own box below it, or in a tooltip on the
    /// status icon.
    #[must_use]
    pub fn status_variant(mut self, variant: FieldStatusVariant) -> Self {
        self.status_variant = variant;
        self
    }

    /// Why a disabled field is disabled, shown in a tooltip when the pointer
    /// is over it.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    /// Called with the text after each change to it, a pick that empties it
    /// included.
    #[must_use]
    pub fn on_change_query(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change_query = Some(Rc::new(handler));
        self
    }

    /// Called as the list opens and closes.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Called as focus enters the field, whichever of its controls takes it.
    #[must_use]
    pub fn on_focus(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_focus = Some(Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }

    /// Called as focus leaves the field, not as it moves inside it.
    #[must_use]
    pub fn on_blur(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_blur = Some(Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }
}

shared_field_setters!(Tokenizer);

/// What a field remembers between frames.
struct TokenizerState {
    list: Rc<SearchList>,
    editor: Entity<InputState>,
    /// Around everything in the field, to know whether focus is there.
    within: FocusHandle,
    /// Around the button that explains the status, which keeps the focus it
    /// takes.
    status: FocusHandle,
    /// The scrolling line of a field in a group.
    line: ScrollHandle,
    /// How many items it held when the text of that line was last scrolled
    /// into view, while it has focus.
    revealed: Cell<Option<usize>>,
    /// This render's items and handler, for the events between renders.
    value: RefCell<Vec<SearchableItem>>,
    on_change: RefCell<Option<TokenizerHandler>>,
    removable: RefCell<Option<Removable>>,
    cleared_message: RefCell<Option<SharedString>>,
}

impl TokenizerState {
    fn can_remove(&self, item: &SearchableItem) -> bool {
        let removable = self.removable.borrow();
        removable.as_ref().is_none_or(|removable| removable(item))
    }

    fn report(
        &self,
        items: Vec<SearchableItem>,
        item: SearchableItem,
        kind: TokenizerChangeKind,
        window: &mut Window,
        cx: &mut App,
    ) {
        let handler = self.on_change.borrow().clone();
        if let Some(handler) = handler {
            handler(&TokenizerChange { items, item, kind }, window, cx);
        }
    }

    fn say(&self, key: &'static str, label: &SharedString, cx: &App) {
        let label = &[("label", label.clone().into())];
        self.list.say(translate(cx, key, label));
    }

    fn focus_text(&self, window: &mut Window, cx: &mut App) {
        self.editor
            .update(cx, |editor, cx| editor.focus(window, cx));
    }

    fn pick(&self, row: &SearchableItem, window: &mut Window, cx: &mut App) {
        let (item, kind) = match self.list.creates(row) {
            Some(text) => (
                SearchableItem::new(text.clone(), text),
                TokenizerChangeKind::Create,
            ),
            None => (row.clone(), TokenizerChangeKind::Add),
        };
        let keeps = self.list.keep(row);
        let mut items = self.value.borrow().clone();
        items.push(item.clone());
        let label = item.label.clone();
        self.report(items, item, kind, window, cx);
        if !keeps {
            self.list.clear(true, window, cx);
        }
        self.say("@astryx.tokenizer.tokenAdded", &label, cx);
        self.focus_text(window, cx);
        window.refresh();
    }

    fn remove(&self, item: &SearchableItem, window: &mut Window, cx: &mut App) {
        let mut items = self.value.borrow().clone();
        items.retain(|held| held.id != item.id);
        let kind = TokenizerChangeKind::Remove;
        self.report(items, item.clone(), kind, window, cx);
        self.say("@astryx.tokenizer.tokenRemoved", &item.label, cx);
        self.focus_text(window, cx);
        window.refresh();
    }

    fn clear(&self, window: &mut Window, cx: &mut App) {
        let items = self.value.borrow().clone();
        let (mut removed, kept): (Vec<_>, Vec<_>) =
            items.into_iter().partition(|item| self.can_remove(item));
        let Some(last) = removed.pop() else {
            return;
        };
        let kind = TokenizerChangeKind::Remove;
        self.report(kept, last, kind, window, cx);
        let message = self.cleared_message.borrow().clone();
        let all = message.unwrap_or_else(|| translate(cx, "@astryx.tokenizer.allRemoved", &[]));
        self.list.say(all);
        self.focus_text(window, cx);
        window.refresh();
    }
}

fn traits() -> TextEntryTraits {
    TextEntryTraits {
        enter_key_hint: Some(EnterKeyHint::Search),
        auto_correct: Some(false),
        ..Default::default()
    }
}

impl RenderOnce for Tokenizer {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let member = self.field.join(cx);
        if member.is_some() {
            // The row of a group is as high as its size, which an explicit
            // one would escape.
            self.field.size_set = false;
            self.field.inherit_size(cx);
        }
        let base = cx.tokens();
        let f = &self.field;
        let status = f.status_type();
        let mut props = f.theme_props();
        props.retain(|(name, _)| matches!(*name, "size" | "status" | "disabled"));
        let scoped = scoped_tokens(&base, Component::Tokenizer, &props, cx);
        let t = scoped.clone().unwrap_or_else(|| base.clone());
        let icons = cx.theme().astryx().icons;
        let themed = base.component(Component::Tokenizer, &props);
        let disabled = f.disabled;
        let holds = !self.value.is_empty();
        let full = self.max_entries.is_some_and(|max| self.value.len() >= max);

        let search = SearchProps {
            source: self.source,
            debounce: self.debounce,
            min_query_length: self.min_query_length,
            max_items: self.max_menu_items,
            entries_on_focus: self.entries_on_focus,
            disabled,
            choices: Some(Choices {
                held: self.value.clone(),
                full,
                creates: self.has_create,
            }),
            on_change_query: self.on_change_query,
            on_open_change: self.on_open_change,
        };
        let slot = window.use_keyed_state(f.id.clone(), cx, |window, cx| {
            EditorSlot::<InputState>::new(traits(), window, cx)
        });
        let state = {
            let (editor, search) = (slot.read(cx).editor.clone(), search.clone());
            let opening = self.opening_query;
            let state = window.use_keyed_state(f.named("state"), cx, move |_, cx| {
                Rc::new(TokenizerState {
                    list: Rc::new(SearchList::new(search).opened_with(opening)),
                    editor,
                    within: cx.focus_handle(),
                    status: cx.focus_handle(),
                    line: ScrollHandle::new(),
                    revealed: Cell::default(),
                    value: RefCell::default(),
                    on_change: RefCell::default(),
                    removable: RefCell::default(),
                    cleared_message: RefCell::default(),
                })
            });
            state.read(cx).clone()
        };
        let list = state.list.clone();
        list.sync(search, window, cx);
        *state.value.borrow_mut() = self.value.clone();
        *state.on_change.borrow_mut() = self.on_change;
        if let Some(slot) = self.text_focus {
            *slot.borrow_mut() = Some(state.editor.read(cx).focus_handle(cx));
        }
        *state.removable.borrow_mut() = self.removable;
        *state.cleared_message.borrow_mut() = self.cleared_message;

        let in_layer = self.overflow == TokenizerOverflowBehavior::UnfocusedLayer;
        // The layer's open field lies over the group's row, not in it.
        let grouped = member.is_some() && !in_layer;
        // Focus on a token of the app's own, or on one a press scrolled to
        // in a group, stays there.
        let presses_stay = grouped || self.render_token.is_some();
        let entered: FocusChangeHandler = {
            let (state, handler) = (state.clone(), self.on_focus);
            Rc::new(move |window, cx| {
                let stays = state.status.contains_focused(window, cx)
                    || (presses_stay && !window.last_input_was_keyboard());
                if !stays && !state.editor.read(cx).focus_handle(cx).is_focused(window) {
                    state.focus_text(window, cx);
                }
                if let Some(handler) = &handler {
                    handler(window, cx);
                }
                window.refresh();
            })
        };
        let left: FocusChangeHandler = {
            let (list, handler) = (list.clone(), self.on_blur);
            Rc::new(move |window, cx| {
                list.close(window, cx);
                if let Some(handler) = &handler {
                    handler(window, cx);
                }
            })
        };
        watch_focus(&f.id, &state.within, Some(entered), Some(left), window, cx);

        let has_focus = state.within.contains_focused(window, cx);
        // A disabled field stays closed over the page.
        let expanded = has_focus && !(in_layer && disabled);
        let truncated = holds && self.overflow != TokenizerOverflowBehavior::None && !expanded;
        // Alone, the layer's line shows no text and no placeholder.
        let bare = in_layer && !expanded;

        let sync = Sync {
            config: EngineConfig {
                placeholder: if holds || bare {
                    SharedString::default()
                } else if f.placeholder.is_empty() {
                    translate(cx, "@astryx.typeahead.searchPlaceholder", &[])
                } else {
                    f.placeholder.clone()
                },
                search: Some(Some(list.is_open())),
                ..f.engine_config(false, 1)
            },
            style: editor_style(&t),
            paddings: Default::default(),
            value: list.query(),
            handlers: Handlers {
                change: Some({
                    let list = list.clone();
                    Rc::new(move |text, window, cx| list.edit(text, window, cx))
                }),
                focus: Some({
                    let list = list.clone();
                    Rc::new(move |window, cx| list.focus(window, cx))
                }),
                blur: None,
                enter: None,
            },
            traits: traits(),
            autofocus: f.autofocus,
        };
        slot.update(cx, |slot, cx| slot.sync(sync, window, cx));
        let editor = state.editor.clone();
        let focus = editor.read(cx).focus_handle(cx);
        let label_press = LabelPress::focus(focus.clone());
        let has_text_focus = focus.is_focused(window);
        let focused = if disabled {
            is_focus_visible(&focus, window)
        } else {
            has_focus
        };

        let one_line = grouped || truncated || bare;
        let floats = in_layer && expanded;
        let row = member.filter(|_| !floats);

        let mut frame =
            FieldFrame::new(&t, &themed, status, focused, disabled).join(row, &themed, &t, cx);
        let border = frame.border_width;
        // What the open field leaves in its place.
        let left_behind = floats.then(|| {
            FieldFrame::new(&t, &themed, status, false, disabled)
                .join(member, &themed, &t, cx)
                .without_hover()
        });
        // Tokens sit as far in as their corners are concentric with the
        // field's (`TOKEN_ROW_INSET`).
        let inset = t.space.s1 - 1.0;
        let text_inset = t.space.s2 - t.space.s1 + 1.0;
        let [block, inline] = if holds {
            [inset, inset]
        } else {
            [t.space.s1, t.space.s2]
        };
        let own_inline = themed_padding_inline(&themed);
        let [pad_top, pad_bottom] = themed_padding_block(&themed).unwrap_or([block; 2]);
        let [pad_start, pad_end] = own_inline.unwrap_or([inline; 2]);
        let group = hover_group("tokenizer", &f.id);
        // The rings go over a scrolling line's fades.
        let scrolls = (grouped && !truncated && !bare).then(|| {
            let corners = frame.corners.map(|corner| (corner - border).max(0.0));
            (corners, frame.take_rings(group.clone()))
        });

        let placed = place(
            &f.named("popup"),
            PopoverPlacement::Below,
            PopoverAlignment::Start,
            t.space.s1,
            window,
            cx,
        );
        let measures = placed.measure_trigger(list.is_open());
        let pick: Pick = {
            let state = state.clone();
            Rc::new(move |item, window, cx| state.pick(item, window, cx))
        };
        let nothing = list.found_nothing().then(|| {
            let content = self.empty_search_text.as_mut();
            match content {
                Some(content) => plain_text(content),
                None => Some(translate(cx, "@astryx.typeahead.emptySearchResults", &[])),
            }
        });
        let popup = SearchPopup {
            id: f.named("popup"),
            size: f.size,
            value: None,
            render_item: self.render_item,
            empty: self.empty_search_text,
            placed,
            gap: t.space.s1,
            width: self.menu_width,
            on_pick: pick.clone(),
        }
        .render(&list, &t, window, cx);
        let said = match (list.said(), nothing.flatten()) {
            (Some(said), Some(nothing)) => Some(format!("{said} {nothing}").into()),
            (said, nothing) => said.or(nothing),
        }
        .map(|text| announcement(f.named("said"), text));
        let option = list.said_option();
        let option = option.map(|text| announcement(f.named("said-option"), text));

        let tokens: Vec<AnyElement> = self
            .value
            .iter()
            .map(|item| {
                let remove: RemoveToken = {
                    let (state, item) = (state.clone(), item.clone());
                    Rc::new(move |window, cx| {
                        if !disabled {
                            state.remove(&item, window, cx);
                        }
                    })
                };
                match &self.render_token {
                    Some(render) => div()
                        .flex()
                        .flex_none()
                        .max_w_full()
                        .child(render(item, remove, window, cx))
                        .into_any_element(),
                    None => Token::new(
                        ElementId::from((f.named("token"), item.id.clone())),
                        item.label.clone(),
                    )
                    .size(f.size)
                    .disabled(disabled)
                    .faded_by(DISABLED_OPACITY)
                    .when(!disabled, |token| {
                        token.on_remove(move |_, window, cx| remove(window, cx))
                    })
                    .flex_none()
                    .max_w_full()
                    .into_any_element(),
                }
            })
            .collect();

        let rem = f32::from(window.rem_size());
        let start = self.start_icon.or_else(|| {
            let glyph = self.start_glyph?.of(icons);
            Some(icon(glyph, rem, t.color.icon_secondary.hsla()).into_any_element())
        });
        // Where the tokens start, after the icon.
        let before = start.as_ref().map_or(0.0, |_| {
            rem + t.space.s1 + if holds && !bare { text_inset } else { 0.0 }
        });
        // The open field's icon stands on the baseline of a line of the text
        // around it, whose descent lifts it off the middle. It reaches above
        // that line where the text does not go as high, and can so be taller
        // than a small token.
        let (above, line_height) = {
            let (stack, body) = (cx.theme().body_font(), &t.text.body);
            let mut face = font(stack.family.clone());
            face.fallbacks = Some(stack.fallbacks.clone());
            face.weight = FontWeight(body.weight);
            let line = ChromeLine::of(&face, px(body.size), body.line_height(), window);
            (line.baseline - rem, body.line_height())
        };
        let start = start.map(|icon| {
            let icon = start_icon(icon, disabled, &t, window);
            if bare {
                return icon;
            }
            div()
                .flex_none()
                .h(px(line_height - above.min(0.0)))
                .pt(px(above.max(0.0)))
                .when(holds, |this| this.ml(px(text_inset)))
                .child(icon)
        });

        let pressed = list.clone();
        let blank = list.query().is_empty();
        let input = slot.read(cx).with_menu(Input::new(&editor));
        let text = if truncated || bare || full {
            // Out of sight, it still takes the focus that opens the field.
            div()
                .absolute()
                .w_0()
                .overflow_hidden()
                .opacity(0.0)
                .child(input)
        } else if !holds {
            input_box(t.text.body.size, window, cx)
                .min_w(px(MIN_EMPTY_WIDTH))
                .child(input)
        } else {
            let text = div().flex_grow(1.0).flex_shrink(1.0);
            let shows_caret = has_text_focus && !disabled;
            if grouped {
                text.min_w(px(MIN_TEXT_WIDTH))
                    .flex_basis(px(MIN_TEXT_WIDTH))
                    .pl(px(text_inset))
            } else if blank && !shows_caret {
                // It claims no room, not even the gap, so that it never adds
                // a line of its own.
                text.min_w_0()
                    .flex_basis(px(0.0))
                    .ml(px(-t.space.s1))
                    .overflow_hidden()
            } else if blank {
                // The caret's room lies outside its box, so that a parent that
                // fits this field to its content does not count it.
                text.min_w(px(text_inset))
                    .flex_basis(px(0.0))
                    .pl(px(text_inset))
            } else {
                text.min_w(px(MIN_TEXT_WIDTH))
                    .flex_basis(px(MIN_TEXT_WIDTH))
                    .pl(px(text_inset))
            }
            .child(
                div()
                    .when(blank && shows_caret && !grouped, |this| {
                        this.mr(px(-CARET_ROOM))
                    })
                    .child(input),
            )
        }
        // Focus opens the list by itself; a press in a text that has it opens
        // one that was closed.
        .when(has_text_focus && !disabled, |this| {
            this.capture_any_mouse_down(move |event, window, cx| {
                if event.button == MouseButton::Left {
                    pressed.focus(window, cx);
                }
            })
        });

        let spinner = if list.is_busy() {
            Some(
                Spinner::new(f.named("spinner"))
                    .size(SpinnerSize::Sm)
                    .aria_label(translate(cx, "@astryx.typeahead.loading", &[]))
                    .into_any_element(),
            )
        } else {
            // Beside tokens it keeps its room, so that they do not move as a
            // search starts.
            (holds && !disabled && !full).then(|| {
                let side = px(SpinnerSize::Sm.box_size());
                div().flex_none().size(side).into_any_element()
            })
        };
        let can_clear = self.value.iter().any(|item| state.can_remove(item));
        let clear = (self.has_clear && can_clear && !disabled).then(|| {
            let state = state.clone();
            clear_button(
                f.named("clear"),
                translate(cx, "@astryx.tokenizer.clearAll", &[]),
                move |window, cx| state.clear(window, cx),
                &t,
                window,
                cx,
            )
        });
        let trailing_status = f
            .trailing_status(self.status_variant, member, &t, icons)
            .map(|icon| {
                // A press on the button that explains the status is its own
                // (`isStatusButtonPress`).
                let explains = self.status_variant == FieldStatusVariant::Tooltip;
                div()
                    .id(f.named("status"))
                    .track_focus(&state.status)
                    .flex()
                    .flex_none()
                    .when(explains, |this| {
                        this.on_click(|_, _, cx| cx.stop_propagation())
                    })
                    .child(icon)
            });
        let ends = !bare
            && (spinner.is_some()
                || clear.is_some()
                || self.end_content.is_some()
                || trailing_status.is_some());
        // A theme's own padding replaces the room kept for the end controls,
        // which then lie over the tokens.
        let covers = holds && own_inline.is_some() && !grouped;
        let half = f.size.element(&t) / 2.0;
        let lane = ends.then(|| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(t.space.s2))
                .children(spinner)
                .children(self.end_content.take())
                .children(clear)
                .children(trailing_status)
                .map(|this| {
                    if grouped {
                        this.ml(px(inset))
                            .when(holds, |this| this.mr(px(t.space.s2 - inset)))
                    } else if covers {
                        // Centered on the first line, whatever its height.
                        this.absolute()
                            .right(px(border + t.space.s2))
                            .top(px(border + half - 1.0))
                            .h_0()
                    } else {
                        this.self_start()
                            .mt(px(half - 1.0 - pad_top))
                            .ml(px(pad_end))
                            .h_0()
                    }
                })
        });
        let end = if lane.is_some() && !grouped && !covers {
            t.space.s2
        } else {
            pad_end
        };

        let gap = px(t.space.s1);
        let line = |this: Div| {
            this.flex()
                .items_center()
                .gap_x(gap)
                .gap_y(if holds { px(inset) } else { gap })
        };
        let content = if truncated {
            let (style, color) = (t.text.supporting, t.color.text_secondary.hsla());
            // Alone, cut at the border rather than at the padding, which a
            // theme may set to more than the line leaves tokens.
            let [above, below] = if grouped {
                [inset; 2]
            } else {
                [pad_top, pad_bottom]
            };
            line(div())
                .relative()
                .flex_1()
                .min_w_0()
                .self_stretch()
                .mt(px(-above))
                .mb(px(-below))
                .pt(px(above))
                .pb(px(below))
                .overflow_hidden()
                .children(start)
                .child(FittedTokens {
                    tokens,
                    gap,
                    before: px(before),
                    more: Rc::new(move |count, window, cx| {
                        let count = i64::try_from(count).unwrap_or(i64::MAX);
                        let count = &[("count", count.into())];
                        let text = translate(cx, "@astryx.tokenizer.overflowCount", count);
                        div()
                            .flex_none()
                            .px(gap)
                            .type_style(&style)
                            .text_color(color)
                            .when(disabled, |this| this.opacity(DISABLED_OPACITY))
                            .child(exact_line(text).read(window, cx))
                            .into_any_element()
                    }),
                })
                .child(text)
                .into_any_element()
        } else if grouped {
            let reveal = {
                let count = has_text_focus.then_some(self.value.len());
                state.revealed.replace(count) != count && count.is_some()
            };
            let text = text.when(reveal, |this| {
                let line = state.line.clone();
                this.relative().child(
                    canvas(
                        move |text, window, _| reveal_end(&line, text, window),
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
            });
            div()
                .id(f.named("line"))
                .flex_1()
                .min_w_0()
                .self_stretch()
                // Out over the padding, which is the room of a token's focus
                // ring.
                .m(px(-inset))
                .p(px(inset))
                .flex()
                .items_center()
                .overflow_x_scroll()
                .track_scroll(&state.line)
                .contain_scroll(&state.line)
                .child(
                    line(div())
                        .flex_none()
                        .min_w_full()
                        .children(start)
                        .children(tokens)
                        .child(text),
                )
                .into_any_element()
        } else {
            line(div())
                .flex_1()
                .min_w_0()
                .self_stretch()
                .when(!one_line, Div::flex_wrap)
                .when(!bare, |this| this.children(start).children(tokens))
                .child(text)
                .into_any_element()
        };

        let erases = {
            let (state, editor) = (state.clone(), editor.clone());
            move |_: &Backspace, window: &mut Window, cx: &mut App| {
                let text = editor.read(cx);
                let empty = text.value().is_empty() && !text.is_composing();
                let last = state.value.borrow().last().cloned();
                let last = last.filter(|last| empty && !disabled && state.can_remove(last));
                if let Some(last) = last {
                    cx.stop_propagation();
                    state.remove(&last, window, cx);
                }
            }
        };
        let element = px(f.size.element(&t));
        let control = div()
            .id(f.id.clone())
            .role(Role::Group)
            .aria_label(f.label.clone())
            .track_focus(&state.within)
            .group(group.clone())
            .relative()
            .flex()
            .items_center()
            .map(|this| match row {
                Some(member) => this
                    .size_full()
                    .gap(gap)
                    .when(member.disabled, |this| this.opacity(GROUP_DISABLED_OPACITY)),
                None if one_line => this.h(element),
                None => this.min_h(element),
            })
            .pt(px(border + pad_top))
            .pb(px(border + pad_bottom))
            .pl(px(border + pad_start))
            .pr(px(border + end))
            .font_stack(cx.theme().body_font())
            .map(|this| control_type(this, &t.text.body))
            .text_color(t.color.text_primary.hsla())
            .when(!disabled, |this| this.cursor_text())
            .child(frame.render(&t, group.clone()))
            .child(measures)
            .child(content)
            .children(lane)
            .children(popup)
            .children(said)
            .children(option)
            .capture_action(erases)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                // A token's own control has taken the focus by now.
                if !window.default_prevented() {
                    window.prevent_default();
                    if !disabled {
                        focus.focus(window, cx);
                    }
                }
            });
        let control = list.keys(control, &editor, pick, Rc::new(|_, _| false));
        let control = scope(scoped, control);
        let control = if let Some(frame) = left_behind {
            // The field lies over the page from its own place, which keeps
            // the height of its line.
            div()
                .relative()
                .map(|this| match member {
                    Some(member) => member.place(this, border, true),
                    None => this.h(element),
                })
                .child(frame.render(&t, hover_group("tokenizer-place", &self.field.id)))
                .child(
                    deferred(layered(
                        div().absolute().top_0().left_0().w_full().child(control),
                    ))
                    .with_priority(layer_priority(POPUP_PRIORITY - 1)),
                )
                .into_any_element()
        } else if let Some(member) = row {
            // The fades hide what scrolls under them, so they stay out of
            // the opacity of a disabled group.
            let opacity = if disabled { DISABLED_OPACITY } else { 1.0 }
                * if member.disabled {
                    GROUP_DISABLED_OPACITY
                } else {
                    1.0
                };
            let surface = Fade::new(opacity, cx).color(t.color.background_surface);
            let opaque = GroupMember {
                disabled: false,
                ..member
            };
            opaque
                .place(div(), border, true)
                .relative()
                .group(group)
                .child(control)
                .when_some(scrolls, |this, (corners, rings)| {
                    let fades = edge_fades(&state.line, inset, t.space.s6, corners, surface);
                    this.child(
                        div()
                            .absolute()
                            .inset(px(border))
                            .child(fades)
                            .child(rings.opacity(opacity)),
                    )
                })
                .into_any_element()
        } else {
            control
        };
        let control = self.field.explain_editor(
            control,
            self.disabled_message,
            member,
            list.is_busy(),
            window,
            cx,
        );
        // In a group, the group's field draws the label and status.
        match member {
            Some(_) => control,
            None => self
                .field
                .wrap(control, label_press, self.status_variant, &base, window, cx)
                .into_any_element(),
        }
    }
}

/// Draws what goes after the tokens that fit, given how many do not.
type More = Rc<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;

/// The tokens that fit on one line, and how many do not, as Astryx's
/// `OverflowList` shows them with `behavior="observeParent"`.
struct FittedTokens {
    tokens: Vec<AnyElement>,
    gap: Pixels,
    /// The room taken before it on its line, which it counts as its own.
    before: Pixels,
    more: More,
}

impl Element for FittedTokens {
    type RequestLayoutState = ();
    /// How many tokens show, and what follows them.
    type PrepaintState = (usize, Option<AnyElement>);

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        // Here rather than as they are measured, for what the elements around
        // the field publish to the components in it.
        for token in &mut self.tokens {
            token.request_layout(window, cx);
        }
        let style = Style {
            flex_grow: 1.0,
            min_size: size(px(0.0).into(), px(0.0).into()),
            align_self: Some(gpui::AlignSelf::Stretch),
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let natural = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        let sizes: Vec<_> = self
            .tokens
            .iter_mut()
            .map(|token| token.layout_as_root(natural, window, cx))
            .collect();
        let count = sizes.len();
        let most = (self.more)(count, window, cx).layout_as_root(natural, window, cx);
        // Astryx counts in whole pixels (`offsetWidth`).
        let widths: Vec<_> = sizes.iter().map(|size| size.width.round()).collect();
        let room = bounds.size.width + self.before;
        let shown = fit_line(&widths, self.gap, room, most.width.round());
        let mut left = bounds.left();
        let mut place = |element: &mut AnyElement,
                         size: gpui::Size<Pixels>,
                         window: &mut Window,
                         cx: &mut App| {
            let top = bounds.top() + (bounds.size.height - size.height) / 2.0;
            let place = turned(Bounds::new(point(left, top), size), bounds);
            element.prepaint_at(place.origin, window, cx);
            left += size.width + self.gap;
        };
        for (token, size) in self.tokens.iter_mut().zip(sizes).take(shown) {
            place(token, size, window, cx);
        }
        let more = (shown < count).then(|| {
            let mut more = (self.more)(count - shown, window, cx);
            let size = more.layout_as_root(natural, window, cx);
            place(&mut more, size, window, cx);
            more
        });
        (shown, more)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (shown, more): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        for token in self.tokens.iter_mut().take(*shown) {
            token.paint(window, cx);
        }
        if let Some(more) = more {
            more.paint(window, cx);
        }
    }
}

/// Scrolls `line` just enough to show the end of the text at `text`.
fn reveal_end(line: &ScrollHandle, text: Bounds<Pixels>, window: &Window) {
    let view = line.bounds();
    // The line's offset counts from the side it starts at.
    let past = turned(text, view).right() - view.right();
    if past <= px(0.0) {
        return;
    }
    let offset = line.offset();
    line.set_offset(point(offset.x - past, offset.y));
    // `refresh` is ignored while the window draws.
    window.request_animation_frame();
}

/// The ends of a scrolling line fading into `surface` where they hide
/// something, `length` long after a clear band `inset` wide
/// (`scrollEdgeFade.ts`). GPUI has no masks, so they are painted over the
/// tokens, within the `corners` (top-left, top-right, bottom-right,
/// bottom-left) of the padding box this is laid out in.
fn edge_fades(
    line: &ScrollHandle,
    inset: f32,
    length: f32,
    corners: [f32; 4],
    surface: asterism_tokens::Color,
) -> impl IntoElement + use<> {
    let line = line.clone();
    let rtl = is_rtl();
    canvas(
        |_, _, _| {},
        move |field, (), window, _| {
            let (view, scrolled) = (line.bounds(), -line.offset().x);
            let mut hidden = [scrolled, line.max_offset().x - scrolled];
            let mut sides = corners;
            if rtl {
                hidden.reverse();
                let [tl, tr, br, bl] = corners;
                sides = [tr, tl, bl, br];
            }
            let width = px(inset + length);
            let color = surface.hsla();
            let none = px(0.0);
            // A line that ends short of the field's end is clear of its curve.
            let round = |corner: f32, before: Pixels| (px(corner) - before).max(none);
            let (before, after) = (view.left() - field.left(), field.right() - view.right());
            let [tl, tr, br, bl] = sides;
            let start = Corners {
                top_left: round(tl, before),
                bottom_left: round(bl, before),
                ..Corners::default()
            };
            let end = Corners {
                top_right: round(tr, after),
                bottom_right: round(br, after),
                ..Corners::default()
            };
            let ends = [
                (90.0, view.left(), start),
                (270.0, view.right() - width, end),
            ];
            for ((angle, left, corners), hidden) in ends.into_iter().zip(hidden) {
                if hidden <= px(1.0) {
                    continue;
                }
                let fade = linear_gradient(
                    angle,
                    linear_color_stop(color, inset / (inset + length)),
                    linear_color_stop(color.opacity(0.0), 1.0),
                );
                let band = Bounds::new(point(left, view.top()), size(width, view.size.height));
                window.paint_quad(fill(band, fade).corner_radii(corners));
            }
        },
    )
    .absolute()
    .inset_0()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ElementSize, InputStatus};

    #[test]
    fn tokenizer_builder() {
        let ada = SearchableItem::new("ada", "Ada Lovelace");
        let field = Tokenizer::new("reviewers", "Reviewers", [ada.clone()])
            .value([ada.clone()])
            .placeholder("Search people")
            .description("Who reviews")
            .size(ElementSize::Lg)
            .disabled(true)
            .disabled_message("Locked")
            .required(true)
            .status(InputStatus::error("Pick someone"))
            .status_variant(FieldStatusVariant::Detached)
            .width(px(320.0))
            .label_hidden(true)
            .autofocus(true)
            .start_icon(div())
            .end_content("1 of 3")
            .has_clear(true)
            .has_create(true)
            .has_entries_on_focus(true)
            .max_entries(3)
            .max_menu_items(4)
            .menu_width(px(400.0))
            .min_query_length(2)
            .debounce(Duration::ZERO)
            .empty_search_text("Nobody")
            .token_overflow_behavior(TokenizerOverflowBehavior::UnfocusedLayer)
            .render_item(|item, _, _| crate::TypeaheadItem::new(item))
            .render_token(|item, _, _, _| Token::new(item.id.clone(), item.label.clone()))
            .on_change(|_, _, _| {})
            .on_change_query(|_, _, _| {})
            .on_open_change(|_, _, _| {})
            .on_focus(|_, _, _| {})
            .on_blur(|_, _, _| {});
        assert_eq!(field.value, [ada]);
        assert_eq!(field.field.size, ElementSize::Lg);
        assert!(field.field.disabled && field.field.autofocus && field.field.required);
        assert_eq!(field.disabled_message.as_deref(), Some("Locked"));
        assert_eq!(field.status_variant, FieldStatusVariant::Detached);
        assert!(field.has_clear && field.has_create && field.entries_on_focus);
        assert!(field.start_icon.is_some() && field.end_content.is_some());
        assert_eq!(field.max_entries, Some(3));
        assert_eq!((field.max_menu_items, field.min_query_length), (4, 2));
        assert_eq!(field.menu_width, Some(px(400.0)));
        assert_eq!(field.overflow, TokenizerOverflowBehavior::UnfocusedLayer);
        assert!(field.debounce.is_zero() && field.empty_search_text.is_some());
        assert!(field.render_item.is_some() && field.render_token.is_some());
        assert!(field.on_change.is_some() && field.on_change_query.is_some());
        assert!(field.on_open_change.is_some());
        assert!(field.on_focus.is_some() && field.on_blur.is_some());
    }

    #[test]
    fn a_line_keeps_room_for_the_count_of_the_rest() {
        let fits = |widths: &[f32], room: f32| {
            let widths: Vec<_> = widths.iter().map(|width| px(*width)).collect();
            fit_line(&widths, px(4.0), px(room), px(50.0))
        };
        assert_eq!(fits(&[], 0.0), 0);
        assert_eq!(fits(&[40.0, 40.0], 84.0), 2);
        // The last is narrower than the count, and all fit without it.
        assert_eq!(fits(&[40.0, 10.0], 54.0), 2);
        assert_eq!(fits(&[40.0, 40.0], 83.0), 0);
        assert_eq!(fits(&[40.0, 40.0, 40.0], 98.0), 1);
        assert_eq!(fits(&[40.0, 40.0, 40.0], 93.0), 0);
        assert_eq!(fits(&[400.0], 100.0), 0);
    }
}
