use std::{cell::RefCell, ops::Range, path::PathBuf, rc::Rc, time::Duration};

use gpui::{
    AnyElement, App, AppContext as _, ClipboardEntry, Context, DragMoveEvent, Edges, ElementId,
    Entity, ExternalPaths, Focusable as _, FontWeight, Image, InteractiveElement as _, IntoElement,
    Keystroke, KeystrokeEvent, MouseButton, ParentElement as _, Pixels, PlatformInput,
    Refineable as _, RenderOnce, Role, SharedString, StyleRefinement, Styled, Subscription,
    TextStyle, WeakEntity, Window,
    base::input::{
        IndentInline, InlineTokenContext, InputAccessibility, InputEditorStyle, InputEvent,
        OutdentInline, Paste, Textarea, TextareaState,
    },
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{div, is_rtl};

use super::{
    ChatComposerToken,
    composer_draft::{
        CHIP_SPACE, DraftTokens, History, Inserted, Query, TriggerRule, chip_before, chip_end,
        query_at, trim, utf16_len,
    },
    composer_trigger::{ChatComposerInsert, ChatComposerTrigger, Menu, MenuView},
    pasted_text::{ChatPastedTextToken, pasted_text_label},
};
use crate::{
    AsterismStyled as _,
    components::{
        copied::announcement,
        search_source::{Source, matching},
        text_area::{ENGINE_WRAP_MARGIN, tab_away, wrapped_placeholder},
        text_field::{Engine as _, EnterKeyHint, TextEntryTraits, caret, editor_style},
        text_menu::TextMenu,
        tooltip::content_area_in,
    },
    container::current_scoped,
    fade::Fade,
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The height of a line (Astryx's `LINE_HEIGHT_PX`).
const LINE_HEIGHT: f32 = 22.0;

/// The longest text a paste puts in as it is, and past which a chip offers a
/// preview of what it stands for, in UTF-16 units.
const PASTE_LIMIT: usize = 200;

pub(super) type TextHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type PasteHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App) -> bool>;
type KeyHandler = Rc<dyn Fn(&Keystroke, &mut Window, &mut App) -> bool>;
type FilesHandler = Rc<dyn Fn(&[ChatComposerFile], &mut Window, &mut App)>;
type PasteToken = Rc<dyn Fn(&str) -> ChatComposerToken>;

/// What a `ChatComposer` tells the input and the send button in it (Astryx's
/// `ChatComposerContext`).
#[derive(Clone)]
pub(super) struct ComposerContext {
    pub(super) value: SharedString,
    pub(super) placeholder: Option<SharedString>,
    pub(super) disabled: bool,
    pub(super) stop_shown: bool,
    pub(super) can_send: bool,
    pub(super) on_change: TextHandler,
    pub(super) on_submit: TextHandler,
    pub(super) on_stop: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    /// The input in the composer, which a click beside it focuses.
    pub(super) input: ChatComposerInputHandle,
}

/// A file dropped on a [`ChatComposerInput`] or pasted into it.
#[derive(Clone, Debug)]
pub enum ChatComposerFile {
    Path(PathBuf),
    /// An image copied without a file, such as a screenshot.
    Image(Image),
}

/// Edits a [`ChatComposerInput`] from outside: keep one, and give it to the
/// input with [`handle`](ChatComposerInput::handle).
///
/// It does nothing until the input has drawn, and edits nothing while the
/// input is disabled.
#[derive(Clone, Default)]
pub struct ChatComposerInputHandle(Rc<RefCell<Option<WeakEntity<ComposerState>>>>);

impl ChatComposerInputHandle {
    fn state(&self) -> Option<Entity<ComposerState>> {
        self.0.borrow().as_ref()?.upgrade()
    }

    fn editable(&self, cx: &App) -> Option<Entity<ComposerState>> {
        self.state().filter(|state| !state.read(cx).props.disabled)
    }

    /// Puts a chip in place of the selection, a space after it and the caret
    /// behind both. The ID returned names the chip for
    /// [`expand_token`](Self::expand_token).
    pub fn insert_token(
        &self,
        token: ChatComposerToken,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<SharedString> {
        let state = self.editable(cx)?;
        let id = state.update(cx, |state, cx| {
            let range = state.editor.read(cx).selected_range();
            state.put_token(range, token, window, cx)
        });
        report(&state, window, cx);
        id
    }

    /// Puts what a chip stands for in its place, as text.
    pub fn expand_token(&self, id: &str, window: &mut Window, cx: &mut App) {
        if let Some(state) = self.editable(cx) {
            expand(&state, id, window, cx);
        }
    }

    /// Puts text in place of the selection.
    pub fn insert_text(&self, text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
        if let Some(state) = self.editable(cx) {
            insert_text(&state, text.into(), window, cx);
        }
    }

    /// Focuses the input, with the caret where it was.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        if let Some(state) = self.state() {
            let focus = state.read(cx).editor.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
        }
    }

    /// Focuses the input with the caret after its text.
    pub(super) fn focus_at_end(&self, window: &mut Window, cx: &mut App) {
        if let Some(state) = self.state() {
            let editor = state.read(cx).editor.clone();
            editor.update(cx, caret_to_end);
            self.focus(window, cx);
        }
    }

    /// The input's text, each chip as the value it stands for.
    #[must_use]
    pub fn value(&self, cx: &App) -> SharedString {
        self.state()
            .map(|state| state.read(cx).value(cx).into())
            .unwrap_or_default()
    }
}

/// The text of a message being written, as Astryx's `ChatComposerInput`: it
/// grows with its lines, holds chips for people and commands, and sends on
/// Enter.
///
/// Shift+Enter breaks the line. With the caret at the start of the text the
/// up arrow brings back the messages sent before. A long text pasted in
/// becomes a chip. Its value is the text with each chip's value in the
/// chip's place, which [`on_change`](Self::on_change) and
/// [`on_submit`](Self::on_submit) report.
///
/// Inside a `ChatComposer` the value, the placeholder and what submitting
/// does come from the composer.
///
/// ```no_run
/// # use gpui_asterism::*;
/// ChatComposerInput::new("message")
///     .trigger(ChatComposerTrigger::new(
///         '/',
///         [SearchableItem::new("help", "Help")],
///         |command| format!("/{} ", command.id()),
///     ))
///     .on_submit(|message, _, _| println!("{message}"));
/// ```
#[derive(IntoElement)]
pub struct ChatComposerInput {
    id: ElementId,
    value: Option<SharedString>,
    placeholder: Option<SharedString>,
    label: Option<SharedString>,
    max_rows: usize,
    disabled: Option<bool>,
    enter_key_hint: EnterKeyHint,
    handle: Option<ChatComposerInputHandle>,
    triggers: Vec<ChatComposerTrigger>,
    props: Props,
    style: StyleRefinement,
}

/// What a render sets that the input's keys and edits read later.
#[derive(Clone)]
struct Props {
    triggers: Rc<[ChatComposerTrigger]>,
    /// The composer around the input, unless the input has its own value.
    context: Option<ComposerContext>,
    disabled: bool,
    history: bool,
    debounce: Duration,
    paste_limit: Option<usize>,
    paste_token: Option<PasteToken>,
    on_change: Option<TextHandler>,
    on_submit: Option<TextHandler>,
    on_key_down: Option<KeyHandler>,
    on_paste: Option<PasteHandler>,
    on_files: Option<FilesHandler>,
}

impl Default for Props {
    fn default() -> Self {
        Self {
            triggers: Rc::from([]),
            context: None,
            disabled: false,
            history: true,
            debounce: Duration::from_millis(150),
            paste_limit: Some(PASTE_LIMIT),
            paste_token: None,
            on_change: None,
            on_submit: None,
            on_key_down: None,
            on_paste: None,
            on_files: None,
        }
    }
}

impl ChatComposerInput {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            placeholder: None,
            label: None,
            max_rows: 8,
            disabled: None,
            enter_key_hint: EnterKeyHint::Send,
            handle: None,
            triggers: Vec::new(),
            props: Props::default(),
            style: StyleRefinement::default(),
        }
    }

    /// Controls the value; [`on_change`](Self::on_change) then asks for the
    /// next one. Words a trigger can
    /// [`deserialize`](ChatComposerTrigger::deserialize) show as chips.
    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// Called with the value after each edit, and with an empty one once a
    /// message is sent.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.props.on_change = Some(Rc::new(handler));
        self
    }

    /// Called with the value, without the space around it, when Enter sends
    /// it. An empty message is not sent.
    #[must_use]
    pub fn on_submit(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.props.on_submit = Some(Rc::new(handler));
        self
    }

    /// "Type a message…" by default, translated.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// The accessible name; "Message input" by default, translated.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The lines it grows to before it scrolls: 8 by default.
    #[must_use]
    pub fn max_rows(mut self, rows: usize) -> Self {
        self.max_rows = rows.max(1);
        self
    }

    /// Dims the input and refuses edits. Its text can still be selected and
    /// copied.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = Some(disabled);
        self
    }

    /// Opens a menu of suggestions at a character. Where two have the same
    /// one, the first counts.
    #[must_use]
    pub fn trigger(mut self, trigger: ChatComposerTrigger) -> Self {
        self.triggers.push(trigger);
        self
    }

    #[must_use]
    pub fn triggers(mut self, triggers: impl IntoIterator<Item = ChatComposerTrigger>) -> Self {
        self.triggers.extend(triggers);
        self
    }

    /// How long typing rests before a trigger's
    /// [`search`](crate::SearchSource::search) runs: 150 ms by default. A
    /// fixed list of items does not wait.
    #[must_use]
    pub fn debounce(mut self, debounce: Duration) -> Self {
        self.props.debounce = debounce;
        self
    }

    /// Whether the arrow keys bring back the messages sent before. On by
    /// default.
    #[must_use]
    pub fn history(mut self, history: bool) -> Self {
        self.props.history = history;
        self
    }

    /// The longest text pasted in as it is, in UTF-16 units; a longer one
    /// becomes a chip. 200 by default, and with `None` every paste stays
    /// text.
    #[must_use]
    pub fn paste_limit(mut self, limit: impl Into<Option<usize>>) -> Self {
        self.props.paste_limit = limit.into();
        self
    }

    /// Makes the chip of a text pasted past the
    /// [`paste_limit`](Self::paste_limit), in place of one that tells its
    /// length.
    #[must_use]
    pub fn paste_token(mut self, token: impl Fn(&str) -> ChatComposerToken + 'static) -> Self {
        self.props.paste_token = Some(Rc::new(token));
        self
    }

    /// Called with a pasted text before it goes in. Return whether the
    /// paste is dealt with, for the input to leave it.
    #[must_use]
    pub fn on_paste(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.props.on_paste = Some(Rc::new(handler));
        self
    }

    /// Called with files dropped on the input or pasted into it.
    #[must_use]
    pub fn on_files(
        mut self,
        handler: impl Fn(&[ChatComposerFile], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.props.on_files = Some(Rc::new(handler));
        self
    }

    /// Called with each key before the input acts on it, but after an open
    /// menu. Return whether the key is dealt with: `true` for Enter keeps
    /// the message from being sent.
    #[must_use]
    pub fn on_key_down(
        mut self,
        handler: impl Fn(&Keystroke, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.props.on_key_down = Some(Rc::new(handler));
        self
    }

    /// What the Return key of a touch keyboard says: Send by default. It is
    /// read when the input first draws.
    #[must_use]
    pub fn enter_key_hint(mut self, hint: EnterKeyHint) -> Self {
        self.enter_key_hint = hint;
        self
    }

    /// Lets `handle` edit and focus the input.
    #[must_use]
    pub fn handle(mut self, handle: &ChatComposerInputHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }
}

impl Styled for ChatComposerInput {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The editor's settings that notify when set, pushed only as they change.
#[derive(Clone, PartialEq)]
struct Config {
    disabled: bool,
    max_rows: usize,
}

/// What an input keeps between frames.
pub(super) struct ComposerState {
    editor: Entity<TextareaState>,
    tokens: DraftTokens,
    inserted: Option<Inserted>,
    history: History,
    /// The value last reported or set.
    reported: String,
    /// The value the caller last set, and what it reads as from the editor.
    /// The two differ for one of only space, which would otherwise be set
    /// again each frame.
    set: Option<(SharedString, String)>,
    menu: Option<Menu>,
    /// The query Escape closed the menu of, while it goes on.
    dismissed: Option<Query>,
    props: Props,
    applied: Option<Config>,
    text_menu: TextMenu<TextareaState>,
    _subscriptions: [Subscription; 3],
}

impl ComposerState {
    fn new(hint: EnterKeyHint, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let traits = TextEntryTraits {
            enter_key_hint: Some(hint),
            ..Default::default()
        };
        let editor = cx.new(|cx| TextareaState::create(traits, window, cx));
        editor.update(cx, |editor, cx| editor.set_submit_on_enter(true, cx));
        let this = cx.weak_entity();
        let text_menu = TextMenu::new(&editor, cx);
        let (held, left) = (text_menu.clone(), text_menu.clone());
        let left = window.on_focus_out(&text_menu.within().clone(), cx, {
            let this = this.clone();
            move |_, window, cx| {
                if left.let_go() {
                    this.update(cx, |this, cx| this.blurred(window, cx)).ok();
                }
            }
        });
        let events = window.subscribe(&editor, cx, move |_, event, window, cx| {
            let Some(this) = this.upgrade() else {
                return;
            };
            if held.holds(event, window, cx) {
                return;
            }
            match event {
                InputEvent::Change => {
                    // An edit made by the input itself is reported by then,
                    // and opens no menu.
                    if report(&this, window, cx) {
                        follow_caret(&this, window, cx);
                    }
                }
                InputEvent::Blur => this.update(cx, |this, cx| this.blurred(window, cx)),
                InputEvent::Focus | InputEvent::PressEnter { .. } => {}
            }
        });
        // The editor binds Enter and the arrow keys to actions, which run
        // before any key listener; an interceptor sees each key first.
        let this = cx.weak_entity();
        let window_id = window.window_handle().window_id();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle().window_id() == window_id
                && let Some(this) = this.upgrade()
                && on_key(&this, event, window, cx)
            {
                cx.stop_propagation();
            }
        });
        Self {
            text_menu,
            editor,
            tokens: DraftTokens::default(),
            inserted: None,
            history: History::default(),
            reported: String::new(),
            set: None,
            menu: None,
            dismissed: None,
            props: Props::default(),
            applied: None,
            _subscriptions: [events, left, keys],
        }
    }

    /// The text with each chip's value in its place; nothing when it is only
    /// space.
    fn value(&self, cx: &App) -> String {
        let content = self.editor.read(cx).content();
        let value = self.tokens.serialize(&content);
        if content.tokens().is_empty() && trim(&value).is_empty() {
            return String::new();
        }
        value
    }

    /// Replaces the text, with the words the triggers know as chips.
    fn show(&mut self, value: &str, window: &mut Window, cx: &mut Context<'_, Self>) {
        let triggers = self.props.triggers.clone();
        let content = self.tokens.restore(value, |word| {
            triggers.iter().find_map(|trigger| {
                let token = trigger.parse(word)?;
                (token.value().as_ref() == word).then_some(token)
            })
        });
        self.editor.update(cx, |editor, cx| {
            editor.set_value(content, window, cx);
            caret_to_end(editor, cx);
        });
    }

    fn sync(
        &mut self,
        props: Props,
        config: Config,
        value: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if props.disabled {
            self.menu = None;
        }
        self.props = props;
        if self.applied.as_ref() != Some(&config) {
            self.editor.update(cx, |editor, cx| {
                editor.set_auto_grow(1, config.max_rows, cx);
                editor.set_disabled(config.disabled, cx);
            });
            self.applied = Some(config);
        }
        // Typing reports the new value first, so this differs only when the
        // caller changed it or refused the edit.
        let Some(value) = value else {
            return;
        };
        let shown = self.value(cx);
        let set = self.set.as_ref();
        if shown == value.as_ref() || set.is_some_and(|set| set.0 == value && set.1 == shown) {
            return;
        }
        self.menu = None;
        self.dismissed = None;
        self.show(&value, window, cx);
        self.reported = value.to_string();
        self.set = Some((value, self.value(cx)));
    }

    fn close_menu(&mut self, cx: &mut Context<'_, Self>) {
        self.dismissed = None;
        if self.menu.take().is_some() {
            cx.notify();
        }
    }

    /// The menu goes with the editor's focus, which a window that is left
    /// keeps. Escape's answer lasts as long as its query.
    fn blurred(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let focus = self.editor.read(cx).focus_handle(cx);
        if !focus.is_focused(window) && self.menu.take().is_some() {
            cx.notify();
        }
    }

    /// Puts a chip at `range` and a space after it, or its value where the
    /// editor takes no chip.
    fn put_token(
        &mut self,
        range: Range<usize>,
        token: ChatComposerToken,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Option<SharedString> {
        let value = token.value().clone();
        let chip = self.tokens.add(token);
        let id = chip.id().clone();
        let inserted = &mut self.inserted;
        self.editor.update(cx, |editor, cx| {
            editor.begin_undo_group();
            let put = editor
                .replace_range_with_token(range.clone(), chip, window, cx)
                .is_ok();
            if put {
                editor.insert(CHIP_SPACE, window, cx);
                *inserted = Some(Inserted {
                    caret: editor.selected_range().start,
                    text: editor.content().text().clone(),
                });
            } else {
                editor.set_selected_range(range, cx);
                editor.replace(value, window, cx);
            }
            editor.end_undo_group();
            put.then_some(id)
        })
    }

    fn put_text(
        &mut self,
        range: Range<usize>,
        text: SharedString,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.editor.update(cx, |editor, cx| {
            editor.set_selected_range(range, cx);
            editor.replace(text, window, cx);
        });
    }
}

fn caret_to_end(editor: &mut TextareaState, cx: &mut Context<'_, TextareaState>) {
    let end = editor.value().len();
    editor.set_selected_range(end..end, cx);
}

/// Tells the callers a value they have not heard yet. Returns whether there
/// was one.
fn report(this: &Entity<ComposerState>, window: &mut Window, cx: &mut App) -> bool {
    let news = this.update(cx, |this, cx| {
        let value = this.value(cx);
        if value == this.reported {
            return None;
        }
        this.reported.clone_from(&value);
        let around = this.props.context.as_ref().map(|c| c.on_change.clone());
        let own = this.props.on_change.clone();
        Some((SharedString::from(value), [around, own]))
    });
    let Some((value, handlers)) = news else {
        return false;
    };
    for handler in handlers.into_iter().flatten() {
        handler(&value, window, cx);
    }
    true
}

fn insert_text(
    this: &Entity<ComposerState>,
    text: SharedString,
    window: &mut Window,
    cx: &mut App,
) {
    this.update(cx, |this, cx| {
        let range = this.editor.read(cx).selected_range();
        this.put_text(range, text, window, cx);
    });
    report(this, window, cx);
}

fn expand(this: &Entity<ComposerState>, id: &str, window: &mut Window, cx: &mut App) {
    this.update(cx, |this, cx| {
        let content = this.editor.read(cx).content();
        let chip = content.tokens().iter().find(|t| t.token().id() == id);
        if let Some(chip) = chip.map(|chip| chip.range())
            && let Some(value) = this.tokens.get(id).map(|token| token.value().clone())
        {
            let end = chip_end(&content, &chip, this.inserted.as_ref());
            this.put_text(chip.start..end, value, window, cx);
        }
    });
    report(this, window, cx);
}

/// Opens, narrows or closes the menu for the query the caret is in.
fn follow_caret(this: &Entity<ComposerState>, window: &mut Window, cx: &mut App) {
    let search = this.update(cx, |this, cx| {
        let rules: Vec<TriggerRule> = this.props.triggers.iter().map(|t| t.rule()).collect();
        if rules.is_empty() {
            return None;
        }
        let editor = this.editor.read(cx);
        let caret = editor.selected_range();
        let query = caret
            .is_empty()
            .then(|| query_at(&editor.content(), caret.start, &rules))
            .flatten();
        let Some(query) = query else {
            this.close_menu(cx);
            return None;
        };
        let same = |other: &Query| other.character == query.character && other.start == query.start;
        if let Some(dismissed) = &this.dismissed {
            if same(dismissed) && query.text.starts_with(&dismissed.text) {
                return None;
            }
            this.dismissed = None;
        }
        match &mut this.menu {
            Some(menu) if same(&menu.query) => {
                if menu.query.text == query.text {
                    return None;
                }
                menu.query = query.clone();
            }
            menu => *menu = Some(Menu::new(query.clone())),
        }
        cx.notify();
        Some((this.props.triggers[query.trigger].clone(), query.text))
    });
    if let Some((trigger, text)) = search {
        search_items(this, trigger, text, window, cx);
    }
}

fn search_items(
    this: &Entity<ComposerState>,
    trigger: ChatComposerTrigger,
    text: String,
    window: &mut Window,
    cx: &mut App,
) {
    let search = match &trigger.source.0 {
        Source::Fixed(items) => {
            let items = matching(items, &text);
            this.update(cx, |this, _| {
                if let Some(menu) = &mut this.menu {
                    menu.pending = None;
                    menu.answer(items, &trigger);
                }
            });
            return;
        }
        Source::Search { search, .. } => search.clone(),
        Source::Staged { .. } => return,
    };
    let debounce = this.read(cx).props.debounce;
    let weak = this.downgrade();
    // A newer search, or the menu closing, drops the task and with it an
    // answer that would come too late.
    let pending = window.spawn(cx, async move |cx| {
        if !debounce.is_zero() {
            cx.background_executor().timer(debounce).await;
        }
        let Ok(items) = cx.update(|window, cx| search(&text, window, cx)) else {
            return;
        };
        let items = items.await;
        let _ = weak.update(cx, |this, cx| {
            if let Some(menu) = &mut this.menu {
                menu.answer(items, &trigger);
                cx.notify();
            }
        });
    });
    this.update(cx, |this, _| {
        if let Some(menu) = &mut this.menu {
            menu.loading = true;
            menu.pending = Some(pending);
        }
    });
}

/// Puts the item at `ix` of the menu in place of the query.
fn choose(this: &Entity<ComposerState>, ix: usize, window: &mut Window, cx: &mut App) {
    let chosen = this.update(cx, |this, cx| {
        let menu = this.menu.as_ref()?;
        let item = menu.items.get(ix)?.clone();
        let query = menu.query.clone();
        let trigger = this.props.triggers.get(query.trigger)?.clone();
        this.close_menu(cx);
        Some((trigger, item, query))
    });
    let Some((trigger, item, query)) = chosen else {
        return;
    };
    let insert = trigger.select(&item);
    this.update(cx, |this, cx| {
        let caret = this.editor.read(cx).selected_range().end;
        let range = query.start..caret.max(query.start);
        match insert {
            ChatComposerInsert::Text(text) => this.put_text(range, text, window, cx),
            ChatComposerInsert::Token(token) => {
                this.put_token(range, token, window, cx);
            }
        }
    });
    report(this, window, cx);
}

fn submit(this: &Entity<ComposerState>, window: &mut Window, cx: &mut App) {
    let sent = this.update(cx, |this, cx| {
        let value = this.value(cx);
        let message = trim(&value).to_owned();
        if message.is_empty() {
            return None;
        }
        if this.props.history {
            this.history.push(message.clone());
        }
        this.close_menu(cx);
        Some((SharedString::from(message), this.props.on_submit.clone()))
    });
    let Some((message, handler)) = sent else {
        return;
    };
    if let Some(handler) = handler {
        handler(&message, window, cx);
    }
    this.update(cx, |this, cx| this.show("", window, cx));
    report(this, window, cx);
}

/// Acts on a key before the editor does. Returns whether it took the key.
fn on_key(
    this: &Entity<ComposerState>,
    event: &KeystrokeEvent,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let (editor, on_key_down) = {
        let this = this.read(cx);
        let editor = this.editor.read(cx);
        // An input method uses these keys to pick its candidates.
        if this.props.disabled
            || editor.is_composing()
            || !editor.focus_handle(cx).is_focused(window)
        {
            return false;
        }
        (this.editor.clone(), this.props.on_key_down.clone())
    };
    let keystroke = &event.keystroke;
    let key = keystroke.key.as_str();
    if on_menu_key(this, key, window, cx) {
        return true;
    }
    if on_key_down.is_some_and(|handler| handler(keystroke, window, cx)) {
        return true;
    }
    let plain = !keystroke.modifiers.modified();
    match key {
        "enter" if !keystroke.modifiers.shift => {
            submit(this, window, cx);
            true
        }
        "backspace" if plain => {
            let caret = editor.read(cx).selected_range();
            let chip = caret
                .is_empty()
                .then(|| {
                    let inserted = this.read(cx).inserted.as_ref();
                    chip_before(&editor.read(cx).content(), caret.start, inserted)
                })
                .flatten();
            let Some(chip) = chip else {
                return false;
            };
            this.update(cx, |this, cx| {
                this.put_text(chip, SharedString::default(), window, cx)
            });
            report(this, window, cx);
            true
        }
        "up" | "down" if plain => recall(this, key == "up", window, cx),
        _ => false,
    }
}

fn on_menu_key(this: &Entity<ComposerState>, key: &str, window: &mut Window, cx: &mut App) -> bool {
    let choice = {
        let menu = this.read(cx).menu.as_ref();
        let Some(menu) = menu.filter(|menu| menu.shown()) else {
            return false;
        };
        menu.choice().map(|_| menu.highlighted)
    };
    match (key, choice) {
        ("escape", _) => {
            this.update(cx, |this, cx| {
                let query = this.menu.as_ref().map(|menu| menu.query.clone());
                this.close_menu(cx);
                this.dismissed = query;
            });
            true
        }
        // The menu keeps the arrows even with nothing to choose, so they
        // never bring back a message under it.
        ("up" | "down", _) => {
            this.update(cx, |this, cx| {
                if let Some(menu) = &mut this.menu {
                    menu.step(key == "down");
                    cx.notify();
                }
            });
            true
        }
        ("enter" | "tab", Some(ix)) => {
            choose(this, ix, window, cx);
            true
        }
        _ => false,
    }
}

/// Brings back a message sent before, all of it selected, when the caret is
/// at the edge of the text the key points past. A selection of the whole
/// text is at both, so the key pressed again goes on.
fn recall(this: &Entity<ComposerState>, back: bool, window: &mut Window, cx: &mut App) -> bool {
    let shown = this.update(cx, |this, cx| {
        if !this.props.history {
            return false;
        }
        let editor = this.editor.read(cx);
        let selection = editor.selected_range();
        let (at_start, at_end) = (selection.start == 0, selection.end == editor.value().len());
        let past_edge = if back { at_start } else { at_end };
        if !past_edge || !(selection.is_empty() || (at_start && at_end)) {
            return false;
        }
        let draft = this.value(cx);
        let message = if back {
            this.history.previous(|| draft)
        } else {
            this.history.next()
        };
        let Some(message) = message else {
            return false;
        };
        this.show(&message, window, cx);
        this.editor
            .update(cx, |editor, cx| editor.select_all(window, cx));
        true
    });
    if shown {
        report(this, window, cx);
    }
    shown
}

/// Pastes the clipboard. Returns whether it did, as the editor pastes what
/// only it can read.
fn paste(this: &Entity<ComposerState>, window: &mut Window, cx: &mut App) -> bool {
    let props = this.read(cx).props.clone();
    if props.disabled {
        return true;
    }
    let Some(item) = cx.read_from_clipboard() else {
        return false;
    };
    let files: Vec<_> = item
        .entries()
        .iter()
        .flat_map(|entry| match entry {
            ClipboardEntry::ExternalPaths(paths) => files_at(paths),
            ClipboardEntry::Image(image) => vec![ChatComposerFile::Image(image.clone())],
            ClipboardEntry::String(_) => Vec::new(),
        })
        .collect();
    if !files.is_empty() {
        if let Some(handler) = props.on_files {
            handler(&files, window, cx);
        }
        return true;
    }
    let Some(text) = item.text().filter(|text| !text.is_empty()) else {
        return false;
    };
    let text = SharedString::from(text.replace("\r\n", "\n"));
    if props
        .on_paste
        .is_some_and(|handler| handler(&text, window, cx))
    {
        report(this, window, cx);
        return true;
    }
    if props
        .paste_limit
        .is_none_or(|limit| utf16_len(&text) <= limit)
    {
        insert_text(this, text, window, cx);
        return true;
    }
    let token = match props.paste_token {
        Some(token) => token(&text),
        None => ChatComposerToken::new(text.clone(), pasted_text_label(&text, cx)),
    };
    this.update(cx, |this, cx| {
        let range = this.editor.read(cx).selected_range();
        this.put_token(range, token, window, cx);
    });
    report(this, window, cx);
    true
}

fn files_at(paths: &ExternalPaths) -> Vec<ChatComposerFile> {
    paths
        .paths()
        .iter()
        .cloned()
        .map(ChatComposerFile::Path)
        .collect()
}

/// Draws a chip in a line of the text.
fn chip(
    state: &WeakEntity<ComposerState>,
    context: &InlineTokenContext,
    fade: Option<Fade>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id = context.token().id().clone();
    let token = state.upgrade().and_then(|state| {
        let state = state.read(cx);
        let previews = state.props.paste_limit.is_some();
        Some((state.tokens.get(&id)?.clone(), previews))
    });
    let element = match token {
        Some((token, true)) if token.is_badge() && utf16_len(token.value()) > PASTE_LIMIT => {
            let state = state.clone();
            ChatPastedTextToken::new(id.clone(), token.value().clone())
                .faded(fade)
                .when(!context.is_disabled(), |this| {
                    this.on_expand(move |(), window, cx| {
                        if let Some(state) = state.upgrade() {
                            expand(&state, &id, window, cx);
                            // The button goes with its chip.
                            let focus = state.read(cx).editor.read(cx).focus_handle(cx);
                            window.focus(&focus, cx);
                        }
                    })
                })
                .into_any_element()
        }
        Some((token, _)) => token.render(fade, window, cx),
        None => context.token().label().clone().into_any_element(),
    };
    div()
        .flex()
        .items_center()
        .h(context.line_height())
        .child(element)
        .into_any_element()
}

/// The menu over the page, once the editor has placed its character.
fn menu(
    state: &Entity<ComposerState>,
    id: &ElementId,
    text: &TextStyle,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let view = state.update(cx, |state, cx| {
        let editor = state.editor.read(cx);
        let menu = state.menu.as_mut().filter(|menu| menu.shown())?;
        let trigger = state.props.triggers.get(menu.query.trigger)?.clone();
        let at = menu.query.start + menu.query.character.len_utf8();
        let Some(caret) = editor.range_to_bounds(&(at..at)) else {
            window.request_animation_frame();
            return None;
        };
        Some(MenuView::new(
            (id.clone(), "menu").into(),
            menu,
            trigger,
            content_area_in(caret, text, window),
        ))
    })?;
    let hover = state.clone();
    let choice = state.clone();
    let out = state.clone();
    Some(
        MenuView {
            on_select: Rc::new(move |ix, window, cx| choose(&choice, ix, window, cx)),
            on_hover: Rc::new(move |ix, _, cx| {
                hover.update(cx, |state, cx| {
                    if state.menu.as_mut().is_some_and(|menu| menu.hover(ix)) {
                        cx.notify();
                    }
                });
            }),
            // A press in the text moves the caret, which may stay in the
            // query.
            on_press_out: Rc::new(move |event, _, cx| {
                let text: gpui::Bounds<Pixels> = out.read(cx).editor.read(cx).input_bounds();
                if !text.contains(&event.position) {
                    out.update(cx, |state, cx| state.close_menu(cx));
                }
            }),
            ..view
        }
        .render(window, cx),
    )
}

impl RenderOnce for ChatComposerInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let context = current_scoped::<ComposerContext>(cx);
        let hint = self.enter_key_hint;
        let state = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            ComposerState::new(hint, window, cx)
        });
        for handle in self
            .handle
            .iter()
            .chain(context.as_ref().map(|context| &context.input))
        {
            *handle.0.borrow_mut() = Some(state.downgrade());
        }

        let disabled = self
            .disabled
            .or(context.as_ref().map(|context| context.disabled))
            .unwrap_or_default();
        let placeholder = self
            .placeholder
            .or_else(|| context.as_ref()?.placeholder.clone())
            .unwrap_or_else(|| translate(cx, "@astryx.chat.composer.placeholder", &[]));
        let label = self
            .label
            .unwrap_or_else(|| translate(cx, "@astryx.chat.composerInput.label", &[]));
        let on_submit = self
            .props
            .on_submit
            .clone()
            .or_else(|| context.as_ref().map(|context| context.on_submit.clone()));
        // An input with a value of its own reports it to its caller only.
        let around = context.filter(|_| self.value.is_none());
        let value = self
            .value
            .or_else(|| around.as_ref().map(|context| context.value.clone()));
        let has_triggers = !self.triggers.is_empty();
        let props = Props {
            triggers: self.triggers.into(),
            context: around,
            on_submit,
            disabled,
            ..self.props
        };
        let on_files = props.on_files.clone().filter(|_| !disabled);
        let config = Config {
            disabled,
            max_rows: self.max_rows,
        };
        let pad = t.space.s1;
        let style = InputEditorStyle {
            caret: caret(t.color.accent, cx),
            ..editor_style(&t)
        };
        let text_menu = state.read(cx).text_menu.clone();
        let (editor, expanded, searching, option) = state.update(cx, |state, cx| {
            state.sync(props, config, value, window, cx);
            let menu = state.menu.as_ref().filter(|menu| menu.shown());
            let searching = menu
                .filter(|menu| menu.loading)
                .and_then(|menu| state.props.triggers.get(menu.query.trigger))
                .map(|trigger| trigger.searching(cx));
            let option = menu.and_then(Menu::said);
            (state.editor.clone(), menu.is_some(), searching, option)
        });
        // ARIA gives a combobox no lines to speak of, so the role with menus
        // is that and not a multi-line text's.
        let role = if has_triggers {
            Role::ComboBox
        } else {
            Role::MultilineTextInput
        };
        // The room the engine leaves after a line comes out of the end
        // padding, and its box reaches past the rest. Right to left that end
        // is the left, where it starts its lines of Latin text: they keep
        // the whole padding.
        let rtl = is_rtl();
        let paddings = Edges {
            left: px(pad),
            right: px(if rtl { pad } else { 0.0 }),
            ..Edges::default()
        };
        let overhang = if rtl { 0.0 } else { ENGINE_WRAP_MARGIN - pad };
        editor.update(cx, |editor, _| {
            editor.set_editor_style(style);
            editor.set_editor_paddings(paddings);
            editor.set_accessibility(
                InputAccessibility::new(Some(role))
                    .with_label(Some(label))
                    .with_placeholder(Some(placeholder.clone()))
                    .with_expanded(has_triggers.then_some(expanded)),
            );
        });
        let empty = editor.read(cx).value().is_empty();

        let mut style = StyleRefinement::default()
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .line_height(px(LINE_HEIGHT))
            .font_weight(FontWeight(t.font.weight.normal))
            .text_color(t.color.text_primary.hsla());
        style.refine(&self.style);
        let mut text = window.text_style();
        text.refine(&style.text);
        let menu = menu(&state, &self.id, &text, window, cx);
        let chips = state.downgrade();
        // The editor dims its own text while disabled, not what a chip draws.
        let fade = disabled.then(|| Fade::new(0.5, cx));
        let (pasted, released) = (state.clone(), state);
        div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_col()
            .min_h(px(LINE_HEIGHT))
            .when(empty, |this| {
                // Behind the caret.
                this.child(
                    wrapped_placeholder(placeholder, disabled, &t)
                        .top_0()
                        .left(px(pad))
                        .right(px(pad)),
                )
            })
            .child(
                div().mr(px(-overhang)).child(
                    text_menu.around(
                        Textarea::new(&editor).token(move |context, window, cx| {
                            chip(&chips, context, fade, window, cx)
                        }),
                        disabled,
                    ),
                ),
            )
            .capture_action(move |_: &Paste, window, cx| {
                if paste(&pasted, window, cx) {
                    cx.stop_propagation();
                }
            })
            // The text leaves Tab to focus navigation, where the engine would
            // indent; the capture phase reaches it first.
            .capture_action(|_: &IndentInline, window, cx| {
                cx.stop_propagation();
                tab_away(true, window, cx);
            })
            .capture_action(|_: &OutdentInline, window, cx| {
                cx.stop_propagation();
                tab_away(false, window, cx);
            })
            // A click can take the caret out of the open query.
            .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                if released.read(cx).menu.is_some() {
                    let state = released.clone();
                    window.defer(cx, move |window, cx| follow_caret(&state, window, cx));
                }
            })
            .when_some(on_files, |this, handler| {
                // GPUI hovers nothing from a key press to the next mouse move,
                // and does not count a file's as one: files dropped right
                // after typing would be lost.
                this.on_drag_move(|drag: &DragMoveEvent<ExternalPaths>, window, cx| {
                    if window.last_input_was_keyboard() {
                        let event = PlatformInput::MouseMove(drag.event.clone());
                        window.defer(cx, |window, cx| {
                            window.dispatch_event(event, cx);
                        });
                    }
                })
                .on_drop(move |paths: &ExternalPaths, window, cx| {
                    handler(&files_at(paths), window, cx);
                })
            })
            .children(
                searching.map(|text| announcement((self.id.clone(), "searching").into(), text)),
            )
            .children(option.map(|text| announcement((self.id.clone(), "option").into(), text)))
            .children(menu)
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SearchableItem;

    #[test]
    fn builder_sets_each_option() {
        let input = ChatComposerInput::new("message");
        assert_eq!((input.max_rows, input.disabled), (8, None));
        assert_eq!(input.enter_key_hint, EnterKeyHint::Send);
        assert_eq!(input.props.paste_limit, Some(200));
        assert_eq!(input.props.debounce, Duration::from_millis(150));
        assert!(input.props.history);

        let handle = ChatComposerInputHandle::default();
        let trigger = || ChatComposerTrigger::new('@', [SearchableItem::new("a", "A")], |_| "a");
        let input = ChatComposerInput::new("message")
            .value("hello")
            .placeholder("Write")
            .label("Message")
            .max_rows(0)
            .disabled(true)
            .trigger(trigger())
            .triggers([trigger()])
            .debounce(Duration::ZERO)
            .history(false)
            .paste_limit(None)
            .paste_token(|text| ChatComposerToken::new(text.to_owned(), "Pasted"))
            .on_change(|_, _, _| {})
            .on_submit(|_, _, _| {})
            .on_paste(|_, _, _| false)
            .on_files(|_, _, _| {})
            .on_key_down(|_, _, _| false)
            .enter_key_hint(EnterKeyHint::Enter)
            .handle(&handle);
        assert_eq!(input.value.as_deref(), Some("hello"));
        assert_eq!(input.placeholder.as_deref(), Some("Write"));
        assert_eq!(input.label.as_deref(), Some("Message"));
        assert_eq!((input.max_rows, input.disabled), (1, Some(true)));
        assert_eq!(input.triggers.len(), 2);
        assert_eq!(input.enter_key_hint, EnterKeyHint::Enter);
        let props = &input.props;
        assert!(props.debounce.is_zero() && !props.history && props.paste_limit.is_none());
        assert!(props.paste_token.is_some() && props.on_change.is_some());
        assert!(props.on_submit.is_some() && props.on_paste.is_some());
        assert!(props.on_files.is_some() && props.on_key_down.is_some());
        assert!(input.handle.is_some_and(|handle| handle.state().is_none()));
    }
}
