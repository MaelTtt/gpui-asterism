//! Astryx's `Typeahead`: a field that searches a source as you type and
//! holds the item picked, and `TypeaheadItem`, what its list shows of one.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use asterism_tokens::{Component, TypeStyle};
use gpui::{
    AnyElement, App, ElementId, Entity, FocusHandle, Focusable as _, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, ParentElement as _, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
    base::input::{Input, InputState},
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::div;

use super::{
    EnterKeyHint, FieldStatusVariant, PopoverAlignment, PopoverPlacement, Spinner, SpinnerSize,
    Token,
    copied::announcement,
    field::{LabelPress, clear_button, described_by},
    focus::{hover_group, is_focus_visible},
    icon::{Glyph, icon},
    input_group::GroupMember,
    popover::place,
    search_list::{OpenChange, Pick, RenderItem, SearchList, SearchPopup, SearchProps, plain_text},
    search_source::{SearchSource, SearchableItem},
    text_field::{
        ChangeHandler, EditorSlot, EngineConfig, FieldFrame, FieldProps, Handlers, Sync,
        TextEntryTraits, control_type, editor_style, input_box, shared_field_setters, start_icon,
    },
    themed_padding_block, themed_padding_inline,
    truncate::truncated_line,
};
use crate::{
    AsterismStyled as _,
    aria::read_id,
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The narrowest the text gets (`styles.input` in `BaseTypeahead.tsx`).
const MIN_TEXT_WIDTH: f32 = 60.0;
/// Astryx's disabled opacity, of a field and of an item.
const DISABLED_OPACITY: f32 = 0.5;

type ItemChange = Rc<dyn Fn(&Option<SearchableItem>, &mut Window, &mut App)>;

/// A field that finds an item as you type, as Astryx's `Typeahead`: a text
/// that searches a source, the results in a list under it, and the item
/// picked in place of the text.
///
/// The value is controlled: [`on_change`](Self::on_change) reports the item
/// picked, or `None` when it is cleared; store it and pass it back through
/// [`value`](Self::value). Up, Down, Home and End move through the results,
/// Enter or a click picks one and Escape closes them. A click on the value
/// edits it; Escape or leaving the field puts it back. In an
/// [`InputGroup`](crate::InputGroup) it takes its place in the row.
///
/// ```no_run
/// # use gpui_asterism::*;
/// let people = [
///     SearchableItem::new("ada", "Ada Lovelace"),
///     SearchableItem::new("grace", "Grace Hopper"),
/// ];
/// Typeahead::new("assignee", "Assignee", people)
///     .placeholder("Search people")
///     .on_change(|person, _, _| println!("{person:?}"));
/// ```
#[derive(IntoElement)]
pub struct Typeahead {
    field: FieldProps,
    source: SearchSource,
    value: Option<SearchableItem>,
    on_change: Option<ItemChange>,
    render_item: Option<RenderItem>,
    empty_search_text: Option<AnyElement>,
    entries_on_focus: bool,
    max_menu_items: usize,
    min_query_length: usize,
    debounce: Duration,
    has_clear: bool,
    start_icon: Option<AnyElement>,
    start_glyph: Option<Glyph>,
    status_variant: FieldStatusVariant,
    disabled_message: Option<SharedString>,
    on_change_query: Option<ChangeHandler>,
    on_open_change: Option<OpenChange>,
    opening_query: SharedString,
}

impl Typeahead {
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
            value: None,
            on_change: None,
            render_item: None,
            empty_search_text: None,
            entries_on_focus: false,
            max_menu_items: 10,
            min_query_length: 1,
            debounce: Duration::from_millis(150),
            has_clear: true,
            start_icon: None,
            start_glyph: None,
            status_variant: FieldStatusVariant::default(),
            disabled_message: None,
            on_change_query: None,
            on_open_change: None,
            opening_query: SharedString::default(),
        }
    }

    /// The text it opens with, which it searches once it has focus.
    #[must_use]
    pub(super) fn opening_query(mut self, query: SharedString) -> Self {
        self.opening_query = query;
        self
    }

    /// The item picked, shown in place of the text.
    #[must_use]
    pub fn value(mut self, value: impl Into<Option<SearchableItem>>) -> Self {
        self.value = value.into();
        self
    }

    /// Called with the item picked, or `None` when the value is cleared.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&Option<SearchableItem>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Draws an item of the list, in place of its label: a
    /// [`TypeaheadItem`] with an icon or a description, or your own.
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

    /// Shown when nothing matches; "No results found" by default,
    /// translated.
    #[must_use]
    pub fn empty_search_text(mut self, content: impl IntoElement) -> Self {
        self.empty_search_text = Some(content.into_any_element());
        self
    }

    /// Lists what the source finds for `""` as the field takes focus, before
    /// anything is typed.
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

    /// Whether a value can be cleared, with a button and with Backspace or
    /// Delete on it, as it can by default. Without, the keys edit it.
    #[must_use]
    pub fn has_clear(mut self, has_clear: bool) -> Self {
        self.has_clear = has_clear;
        self
    }

    /// An icon before the text, in the secondary icon color at Astryx's `sm`
    /// icon size (1rem).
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
}

shared_field_setters!(Typeahead);

/// What a field remembers between frames.
struct TypeaheadState {
    list: Rc<SearchList>,
    editor: Entity<InputState>,
    /// Around everything in the field, to know whether focus is there.
    within: FocusHandle,
    token: FocusHandle,
    /// Whether the value is being edited, so its text shows.
    editing: Cell<bool>,
    /// Whether to focus the value once it shows.
    focus_token: Cell<bool>,
    /// Whether the text takes focus as the field appears. A value it appears
    /// with takes it instead, and clearing that later moves no focus.
    autofocus_text: bool,
    /// This render's value and handler, for the events between renders.
    value: RefCell<Option<SearchableItem>>,
    on_change: RefCell<Option<ItemChange>>,
}

impl TypeaheadState {
    fn report(&self, item: Option<SearchableItem>, window: &mut Window, cx: &mut App) {
        let handler = self.on_change.borrow().clone();
        if let Some(handler) = handler {
            handler(&item, window, cx);
        }
    }

    /// Puts the value's text in the field, all of it selected.
    fn edit(&self, window: &mut Window, cx: &mut App) {
        let Some(value) = self.value.borrow().clone() else {
            return;
        };
        self.editing.set(true);
        self.list.edit(&value.label, window, cx);
        let label = value.label;
        self.editor.update(cx, |editor, cx| {
            editor.set_value(label, window, cx);
            editor.select_all_from_edit_menu(window, cx);
            editor.focus(window, cx);
        });
    }

    /// Shows the value again in place of its text; whether it was edited.
    fn restore(&self, window: &mut Window, cx: &mut App) -> bool {
        let edited = self.editing.replace(false);
        if edited {
            self.list.clear(false, window, cx);
        }
        edited
    }

    fn pick(&self, item: &SearchableItem, window: &mut Window, cx: &mut App) {
        self.editing.set(false);
        self.focus_token.set(true);
        self.report(Some(item.clone()), window, cx);
        self.list.clear(true, window, cx);
    }

    fn clear(&self, window: &mut Window, cx: &mut App) {
        self.list.clear(true, window, cx);
        self.editing.set(false);
        self.report(None, window, cx);
        self.editor
            .update(cx, |editor, cx| editor.focus(window, cx));
    }
}

fn traits() -> TextEntryTraits {
    TextEntryTraits {
        enter_key_hint: Some(EnterKeyHint::Search),
        auto_correct: Some(false),
        ..Default::default()
    }
}

impl RenderOnce for Typeahead {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let member = self.field.join(cx);
        let base = cx.tokens();
        let f = &self.field;
        let status = f.status_type();
        let mut props = f.theme_props();
        props.retain(|(name, _)| matches!(*name, "size" | "status"));
        let scoped = scoped_tokens(&base, Component::Typeahead, &props, cx);
        let t = scoped.clone().unwrap_or_else(|| base.clone());
        let icons = cx.theme().astryx().icons;
        let themed = base.component(Component::Typeahead, &props);
        let disabled = f.disabled;

        let search = SearchProps {
            source: self.source,
            debounce: self.debounce,
            min_query_length: self.min_query_length,
            max_items: self.max_menu_items,
            entries_on_focus: self.entries_on_focus,
            disabled,
            choices: None,
            on_change_query: self.on_change_query,
            on_open_change: self.on_open_change,
        };
        let slot = window.use_keyed_state(f.id.clone(), cx, |window, cx| {
            EditorSlot::<InputState>::new(traits(), window, cx)
        });
        let state = {
            let (editor, search) = (slot.read(cx).editor.clone(), search.clone());
            let (autofocus, holds) = (f.autofocus, self.value.is_some());
            let opening = self.opening_query;
            let state = window.use_keyed_state(f.named("state"), cx, move |_, cx| {
                Rc::new(TypeaheadState {
                    list: Rc::new(SearchList::new(search).opened_with(opening)),
                    editor,
                    within: cx.focus_handle(),
                    token: cx.focus_handle(),
                    editing: Cell::default(),
                    focus_token: Cell::new(autofocus && holds),
                    autofocus_text: autofocus && !holds,
                    value: RefCell::default(),
                    on_change: RefCell::default(),
                })
            });
            state.read(cx).clone()
        };
        let list = state.list.clone();
        list.sync(search, window, cx);
        *state.value.borrow_mut() = self.value.clone();
        *state.on_change.borrow_mut() = self.on_change;
        if self.value.is_none() {
            state.editing.set(false);
        }
        let shown = self.value.clone().filter(|_| !state.editing.get());
        if state.focus_token.take() && shown.is_some() {
            let token = state.token.clone();
            window.defer(cx, move |window, cx| window.focus(&token, cx));
        }

        let placeholder = match &shown {
            Some(_) => SharedString::default(),
            None if f.placeholder.is_empty() => {
                translate(cx, "@astryx.typeahead.searchPlaceholder", &[])
            }
            None => f.placeholder.clone(),
        };
        let sync = Sync {
            config: EngineConfig {
                placeholder,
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
                blur: Some({
                    let state = state.clone();
                    Rc::new(move |window, cx| {
                        if !state.restore(window, cx) {
                            state.list.close(window, cx);
                        }
                    })
                }),
                enter: None,
            },
            traits: traits(),
            autofocus: state.autofocus_text,
        };
        slot.update(cx, |slot, cx| slot.sync(sync, window, cx));
        let editor = state.editor.clone();

        let focus = editor.read(cx).focus_handle(cx);
        let focused = if disabled {
            is_focus_visible(&focus, window)
        } else {
            state.within.contains_focused(window, cx)
        };
        let frame =
            FieldFrame::new(&t, &themed, status, focused, disabled).join(member, &themed, &t, cx);
        let border_width = frame.border_width;
        let [pad_start, pad_end] = themed_padding_inline(&themed).unwrap_or([t.space.s2; 2]);
        // Less a pixel, so that a value does not grow the field.
        let pad = t.space.s1 - 1.0;
        let [pad_top, pad_bottom] = themed_padding_block(&themed).unwrap_or([pad; 2]);
        let group = hover_group("typeahead", &f.id);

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
            value: self.value.as_ref().map(|value| value.id.clone()),
            render_item: self.render_item,
            empty: self.empty_search_text,
            placed,
            gap: t.space.s1,
            width: None,
            on_pick: pick.clone(),
        }
        .render(&list, &t, window, cx);
        let said = nothing
            .flatten()
            .or_else(|| list.said())
            .map(|text| announcement(f.named("said"), text));
        let option = list.said_option();
        let option = option.map(|text| announcement(f.named("said-option"), text));

        // The value is painted over the room of the text, so that the field
        // is as wide with one as without (`tokenOverlay` in `Typeahead.tsx`).
        let text = match &shown {
            Some(_) => div().h(px(t.text.body.line_height())).into_any_element(),
            None => {
                let input = Input::new(&editor);
                slot.read(cx).with_menu(input).into_any_element()
            }
        };
        let clearable = self.has_clear && !disabled;
        let token = shown.as_ref().map(|value| {
            let (edits, keyed) = (state.clone(), state.clone());
            let status = f.status.as_ref().and_then(|status| status.message_text());
            let reason = self.disabled_message.as_ref().filter(|_| disabled);
            let described = described_by([f.description.as_ref(), status, reason]);
            let token = Token::new(f.named("value"), value.label.clone())
                .size(f.size)
                .disabled(disabled)
                .faded_by(DISABLED_OPACITY)
                .named(format!("{} {}", f.label, value.label).into())
                .focus(state.token.clone())
                .on_click(move |_, window, cx| edits.edit(window, cx))
                .when_some(described, Token::description);
            div()
                .absolute()
                .top_0()
                .left(px(-pad))
                // At most as wide as the room of the text, though it starts
                // before it (`max-width: 100%`).
                .w_full()
                .flex()
                .when(!disabled, |this| {
                    let label = value.label.clone();
                    this.on_key_down(move |event: &KeyDownEvent, window, cx| {
                        if !matches!(event.keystroke.key.as_str(), "backspace" | "delete") {
                            return;
                        }
                        cx.stop_propagation();
                        if clearable {
                            keyed.clear(window, cx);
                            let label = &[("label", label.clone().into())];
                            let text = translate(cx, "@astryx.typeahead.selectionCleared", label);
                            keyed.list.say(text);
                        } else {
                            keyed.edit(window, cx);
                        }
                    })
                })
                .child(token)
        });

        let spinner = list.is_busy().then(|| {
            Spinner::new(f.named("spinner"))
                .size(SpinnerSize::Sm)
                .aria_label(translate(cx, "@astryx.typeahead.loading", &[]))
        });
        let clear = (clearable && self.value.is_some()).then(|| {
            let state = state.clone();
            clear_button(
                f.named("clear"),
                translate(cx, "@astryx.typeahead.clearSelection", &[]),
                move |window, cx| state.clear(window, cx),
                &t,
                window,
                cx,
            )
        });
        let trailing_status = f
            .trailing_status(self.status_variant, member, &t, icons)
            .map(|status| {
                // A press on the button that explains the status is its own
                // (`isStatusButtonPress`).
                let explains = self.status_variant == FieldStatusVariant::Tooltip;
                div()
                    .id(f.named("status"))
                    .flex()
                    .flex_none()
                    .when(explains, |this| {
                        this.on_click(|_, _, cx| cx.stop_propagation())
                    })
                    .child(status)
            });
        let has_end = spinner.is_some() || clear.is_some() || trailing_status.is_some();
        let start = self.start_icon.or_else(|| {
            let glyph = self.start_glyph?.of(icons);
            let rem = f32::from(window.rem_size());
            Some(icon(glyph, rem, t.color.icon_secondary.hsla()).into_any_element())
        });

        let pressed = list.clone();
        let was_focused = focus.is_focused(window);
        let lane = div()
            .relative()
            .flex()
            .items_center()
            .self_stretch()
            .flex_1()
            .min_w_0()
            // Focus opens the list by itself; a press in a field that has it
            // opens one that was closed.
            .when(was_focused && !disabled, |this| {
                this.capture_any_mouse_down(move |event, window, cx| {
                    if event.button == MouseButton::Left {
                        pressed.focus(window, cx);
                    }
                })
            })
            .child(
                input_box(t.text.body.size, window, cx)
                    .min_w(px(MIN_TEXT_WIDTH))
                    .child(text),
            )
            .children(token);

        let edits = state.clone();
        let showing = shown.is_some();
        let mut label_press = LabelPress::focus(focus.clone());
        if showing {
            let state = state.clone();
            label_press = label_press.opens(false, move |window, cx| {
                if !state.editing.get() {
                    state.edit(window, cx);
                }
            });
        }
        let control = div()
            .id(f.id.clone())
            .track_focus(&state.within)
            .group(group.clone())
            .relative()
            .flex()
            .items_center()
            .gap(px(t.space.s1))
            .min_h(px(f.size.element(&t)))
            .when_some(member, |this, member: GroupMember| {
                member.place(this, border_width, true)
            })
            .pt(px(border_width + pad_top))
            .pb(px(border_width + pad_bottom))
            .pl(px(border_width + pad_start))
            .pr(px(border_width + pad_end))
            .font_stack(cx.theme().body_font())
            .map(|this| control_type(this, &t.text.body))
            .text_color(t.color.text_primary.hsla())
            .when(!disabled, |this| this.cursor_text())
            .child(frame.render(&t, group))
            .child(measures)
            .children(start.map(|icon| start_icon(icon, disabled, &t, window)))
            .child(lane)
            .when(has_end, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(t.space.s1))
                        .children(spinner)
                        .children(clear)
                        .children(trailing_status),
                )
            })
            .children(popup)
            .children(said)
            .children(option)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                // The field itself never takes focus.
                window.prevent_default();
                if !disabled && !showing {
                    focus.focus(window, cx);
                }
            })
            .when(!disabled && showing, |this| {
                this.on_click(move |_, window, cx| {
                    if !edits.editing.get() {
                        edits.edit(window, cx);
                    }
                })
            });
        let control = list.keys(
            control,
            &editor,
            pick,
            Rc::new(move |window, cx| {
                let restored = state.restore(window, cx);
                if restored {
                    state.focus_token.set(true);
                }
                restored
            }),
        );
        let control = scope(scoped, control);
        let field = &self.field;
        let control = if shown.is_some() {
            // The value has the focus then, and its own description. The
            // group stays: without it the clear button would be another one,
            // and lose the focus Tab gave it from the text.
            let control = field.explain_disabled(control, self.disabled_message, member);
            field.described_group(control, member).into_any_element()
        } else {
            let busy = list.is_busy();
            field.explain_editor(control, self.disabled_message, member, busy, window, cx)
        };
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

/// What a [`Typeahead`]'s list shows of an item, as Astryx's
/// `TypeaheadItem`: its label, with an icon before it and a description
/// under it if you give them. Return one from
/// [`Typeahead::render_item`].
///
/// ```no_run
/// # use gpui_asterism::*;
/// # let people: [SearchableItem; 0] = [];
/// Typeahead::new("assignee", "Assignee", people)
///     .render_item(|person, _, _| TypeaheadItem::new(person).description("Engineer"));
/// ```
#[derive(IntoElement)]
pub struct TypeaheadItem {
    label: SharedString,
    icon: Option<AnyElement>,
    description: Option<SharedString>,
    disabled: bool,
    /// Whether it takes its row's width, and cuts text that does not fit.
    /// One an app returns is as wide as its text, as in Astryx, and the row
    /// clips it.
    fills: bool,
}

impl TypeaheadItem {
    /// The row a list draws by itself.
    pub(super) fn filling(item: &SearchableItem) -> Self {
        Self {
            fills: true,
            ..Self::new(item)
        }
    }

    pub fn new(item: &SearchableItem) -> Self {
        Self {
            label: item.label.clone(),
            icon: None,
            description: None,
            disabled: false,
            fills: false,
        }
    }

    /// An icon or an avatar before the label.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// A line under the label.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Dims the item. It can still be picked, as in Astryx.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for TypeaheadItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let _ = t.component(Component::TypeaheadItem, &[]);
        let label = TypeStyle {
            weight: t.font.weight.normal,
            ..t.text.label
        };
        let line = |text: SharedString, read: Option<ElementId>| {
            div()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(truncated_line(text).read_with(read))
        };
        div()
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .when(self.fills, |this| this.w_full().min_w_0())
            .when(self.disabled, |this| this.opacity(DISABLED_OPACITY))
            .children(self.icon.map(|icon| div().flex().flex_none().child(icon)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        line(self.label, None)
                            .type_style(&label)
                            .text_color(t.color.text_primary.hsla()),
                    )
                    .children(self.description.map(|description| {
                        let read = read_id(&description, None, window, cx);
                        line(description, read)
                            .type_style(&t.text.supporting)
                            .text_color(t.color.text_secondary.hsla())
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ElementSize, InputStatus};

    #[test]
    fn typeahead_builder() {
        let ada = SearchableItem::new("ada", "Ada Lovelace");
        let field = Typeahead::new("assignee", "Assignee", [ada.clone()])
            .value(ada.clone())
            .placeholder("Search people")
            .description("Who reviews")
            .size(ElementSize::Lg)
            .disabled(true)
            .disabled_message("Locked")
            .optional(true)
            .status(InputStatus::error("Pick someone"))
            .status_variant(FieldStatusVariant::Tooltip)
            .width(px(320.0))
            .label_hidden(true)
            .autofocus(true)
            .start_icon(div())
            .has_clear(false)
            .has_entries_on_focus(true)
            .max_menu_items(4)
            .min_query_length(2)
            .debounce(Duration::ZERO)
            .empty_search_text("Nobody")
            .render_item(|item, _, _| TypeaheadItem::new(item))
            .on_change(|_, _, _| {})
            .on_change_query(|_, _, _| {})
            .on_open_change(|_, _, _| {});
        assert_eq!(field.value, Some(ada));
        assert_eq!(field.field.placeholder.as_ref(), "Search people");
        assert_eq!(field.field.size, ElementSize::Lg);
        assert!(field.field.disabled && field.field.autofocus && field.field.label_hidden);
        assert_eq!(field.disabled_message.as_deref(), Some("Locked"));
        assert_eq!(field.status_variant, FieldStatusVariant::Tooltip);
        assert!(!field.has_clear && field.entries_on_focus && field.start_icon.is_some());
        assert_eq!((field.max_menu_items, field.min_query_length), (4, 2));
        assert!(field.debounce.is_zero() && field.render_item.is_some());
        assert!(field.on_change.is_some() && field.on_change_query.is_some());
        assert!(field.on_open_change.is_some());
        let mut empty = field.empty_search_text.expect("a text");
        assert_eq!(plain_text(&mut empty).as_deref(), Some("Nobody"));
        assert_eq!(plain_text(&mut div().into_any_element()), None);
        assert!(field.value.is_some());
    }

    #[test]
    fn typeahead_item_builder() {
        let item = TypeaheadItem::new(&SearchableItem::new("ada", "Ada"))
            .icon(div())
            .description("Mathematician")
            .disabled(true);
        assert_eq!(item.label.as_ref(), "Ada");
        assert_eq!(item.description.as_deref(), Some("Mathematician"));
        assert!(item.icon.is_some() && item.disabled);
    }
}
