//! What `Selector` and `MultiSelector` share: how the list opens and its
//! keys, the trigger box, the search row, and the list's surface.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

use asterism_tokens::{Color, Component, ComponentStyle, Property, Tokens};
use gpui::{
    AnyElement, App, ElementId, FocusHandle, Focusable as _, FontWeight, InteractiveElement as _,
    IntoElement, KeyBinding, KeyDownEvent, MouseButton, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, actions,
    base::{
        actions::{Cancel, Confirm, SelectDown, SelectFirst, SelectLast, SelectUp},
        input::{Input, InputState},
    },
    prelude::FluentBuilder as _,
    px,
};

use crate::{
    aria::{Aria as _, ControlStates},
    mirror::{self, Div, div},
};
use gpui::accesskit::{Action, HasPopup};

use super::{
    AstryxValue as _, Divider, ElementSize, EnterKeyHint, InputStatus, InputStatusType,
    SelectorEntry, SelectorOption, SelectorVariant, Spinner, SpinnerSize, ThemedBox, Tooltip,
    copied::announcement,
    drop_shadows,
    field::{Field, FieldStatusVariant, STATUS_RING_OFFSET, clear_button, status_button},
    focus::{ControlFocus, hover_group, is_focus_visible},
    focus_within::focus_within,
    icon::{Glyph, current_color_icon, icon, turned},
    padding_box,
    popover::{Placed, toward},
    scroll_chain::{ContainScroll as _, scroll_handle},
    text_field::{
        EditorSlot, EngineConfig, FieldFrame, Handlers, Sync, TextEntryTraits, editor_style,
        input_box, shows_focus, status_icon,
    },
    themed_padding_block, themed_padding_inline,
    tooltip::entrance,
    truncate::truncated_line,
    type_to_select::TypeToSelect,
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    fade::{self, Fade, shown},
    i18n::translate,
    scope::scope,
    styled::LayerText as _,
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// The listbox's height cap (`maxHeight: min(300px, …)` in `Selector.tsx`).
const MAX_HEIGHT: f32 = 300.0;
/// Minimum trigger line box, matching `max(..., 20px, 1rem)` in
/// `inputStyles.stylex.ts`.
const MIN_TRIGGER_LINE_HEIGHT: f32 = 20.0;

/// Key context for an open listbox without a search field.
const LISTBOX_CONTEXT: &str = "SelectorListbox";
/// Key context for an open listbox with a search field (Home/End stay with the caret).
const SEARCH_CONTEXT: &str = "SelectorSearch";
/// Key context for the search field while its clear button shows, and for
/// that button: Tab goes from one to the other instead of closing the list,
/// as in Astryx.
const QUERY_CONTEXT: &str = "SelectorQuery";
const CLEAR_CONTEXT: &str = "SelectorClear";

/// Registers the open list's keyboard navigation bindings.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectUp, Some(LISTBOX_CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(LISTBOX_CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(LISTBOX_CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(LISTBOX_CONTEXT)),
        KeyBinding::new("tab", Cancel, Some(LISTBOX_CONTEXT)),
        KeyBinding::new("shift-tab", Cancel, Some(LISTBOX_CONTEXT)),
        KeyBinding::new("up", SelectUp, Some(SEARCH_CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(SEARCH_CONTEXT)),
        KeyBinding::new("pageup", SelectFirst, Some(SEARCH_CONTEXT)),
        KeyBinding::new("pagedown", SelectLast, Some(SEARCH_CONTEXT)),
        KeyBinding::new("tab", Cancel, Some(SEARCH_CONTEXT)),
        KeyBinding::new("shift-tab", Cancel, Some(SEARCH_CONTEXT)),
        KeyBinding::new("tab", ToClear, Some(QUERY_CONTEXT)),
        KeyBinding::new("shift-tab", ToSearch, Some(CLEAR_CONTEXT)),
    ]);
}

actions!(asterism_selector, [ToClear, ToSearch]);

pub(super) type ClearHandler = Rc<dyn Fn(&(), &mut Window, &mut App)>;
pub(super) type OpenChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// The theme targets of one of the two components' parts.
#[derive(Clone, Copy)]
pub(super) struct Targets {
    pub(super) root: Component,
    pub(super) popup: Component,
    pub(super) search: Component,
    pub(super) empty_state: Component,
    pub(super) section_heading: Component,
    pub(super) indicator_icon: Component,
}

pub(super) fn named(id: &ElementId, name: &str) -> ElementId {
    ElementId::NamedChild(Arc::new(id.clone()), name.to_owned().into())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OpenMode {
    Pointer,
    KeyboardFirst,
    KeyboardLast,
    /// On the row a typed letter found.
    KeyboardAt(usize),
}

#[derive(Default)]
pub(super) struct SelectorState {
    pub(super) shown: Cell<bool>,
    pub(super) open_mode: Cell<Option<OpenMode>>,
    pub(super) highlighted: Cell<Option<usize>>,
    pub(super) keyboard_highlight: Cell<bool>,
    pub(super) query: RefCell<SharedString>,
    pub(super) typed: TypeToSelect,
    pub(super) was_open: Cell<bool>,
    pub(super) inside: Cell<bool>,
    /// Whether the open list or its trigger had focus when last drawn.
    held: Cell<bool>,
    /// What the trigger reads out about the last choice.
    pub(super) said: RefCell<Option<SharedString>>,
}

impl SelectorState {
    /// Moves the highlight as the keys ask, which draws a ring on it.
    pub(super) fn highlight_by_key(&self, index: Option<usize>, window: &mut Window) {
        self.highlighted.set(index);
        self.keyboard_highlight.set(true);
        window.refresh();
    }

    /// Moves the highlight to the row under the pointer.
    pub(super) fn highlight_by_pointer(&self, index: usize, window: &mut Window) {
        if self.highlighted.get() != Some(index) || self.keyboard_highlight.get() {
            self.highlighted.set(Some(index));
            self.keyboard_highlight.set(false);
            window.refresh();
        }
    }

    /// Drops a highlight that the rows now shown leave nothing under.
    pub(super) fn check_highlight(&self, items: &[FlatOption]) {
        if let Some(index) = self.highlighted.get()
            && items.get(index).is_none_or(|item| item.disabled)
        {
            self.highlighted.set(None);
        }
    }

    /// The label of the option the keys, not the pointer, are on.
    pub(super) fn key_highlight(&self, items: &[FlatOption]) -> Option<SharedString> {
        let index = self
            .highlighted
            .get()
            .filter(|_| self.keyboard_highlight.get())?;
        items.get(index).map(|item| item.label.clone())
    }

    /// Notes whether the open list has focus (`inside`), and closes a list
    /// without a search field once focus has left it and its trigger. Tab is
    /// bound to an action, so the trigger's key listener never sees it.
    pub(super) fn follow_focus(
        &self,
        inside: bool,
        has_search: bool,
        trigger: &FocusHandle,
        request: &OpenChangeHandler,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inside.set(inside);
        let held = inside || trigger.is_focused(window);
        if self.held.replace(held) && !held && !has_search && window.focused(cx).is_some() {
            let request = request.clone();
            window.defer(cx, move |window, cx| request(&false, window, cx));
        }
    }
}

/// What a search says: how many options it found, disabled ones too, by the
/// message `count_key`, or `empty` when there are none.
pub(super) fn search_results(
    count_key: &str,
    options: &[FlatOption],
    empty: &SharedString,
    cx: &App,
) -> SharedString {
    match options.len() {
        0 => empty.clone(),
        count => translate(cx, count_key, &[("count", count.into())]),
    }
}

#[derive(Clone)]
pub(super) struct FlatOption {
    pub(super) value: SharedString,
    pub(super) label: SharedString,
    pub(super) label_lower: String,
    pub(super) disabled: bool,
}

impl From<&SelectorOption> for FlatOption {
    fn from(option: &SelectorOption) -> Self {
        Self {
            value: option.value.clone(),
            label: option.label.clone(),
            label_lower: option.label.to_lowercase(),
            disabled: option.disabled,
        }
    }
}

pub(super) fn flatten_options(entries: &[SelectorEntry]) -> Vec<FlatOption> {
    entries
        .iter()
        .flat_map(|entry| match entry {
            SelectorEntry::Option(option) => std::slice::from_ref(option),
            SelectorEntry::Section(section) => &section.options,
            SelectorEntry::Divider => &[],
        })
        .map(FlatOption::from)
        .collect()
}

pub(super) fn matches_query(label_lower: &str, query_lower: &str) -> bool {
    query_lower.is_empty() || label_lower.contains(query_lower)
}

pub(super) fn find_opening_index(
    items: &[FlatOption],
    value: Option<&SharedString>,
    from_end: bool,
) -> Option<usize> {
    if let Some(value) = value
        && let Some(idx) = items
            .iter()
            .position(|item| &item.value == value && !item.disabled)
    {
        return Some(idx);
    }
    if from_end {
        items.iter().rposition(|item| !item.disabled)
    } else {
        items.iter().position(|item| !item.disabled)
    }
}

pub(super) fn step_highlight(
    items: &[FlatOption],
    current: Option<usize>,
    motion: Motion,
) -> Option<usize> {
    let enabled: Vec<usize> = items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| (!item.disabled).then_some(i))
        .collect();
    if enabled.is_empty() {
        return None;
    }
    match motion {
        Motion::Next => {
            let pos = current
                .and_then(|c| enabled.iter().position(|&i| i == c))
                .map_or(0, |p| (p + 1).min(enabled.len() - 1));
            Some(enabled[pos])
        }
        Motion::Previous => {
            let pos = current
                .and_then(|c| enabled.iter().position(|&i| i == c))
                .map_or(enabled.len() - 1, |p| p.saturating_sub(1));
            Some(enabled[pos])
        }
        Motion::First => enabled.first().copied(),
        Motion::Last => enabled.last().copied(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Motion {
    Next,
    Previous,
    First,
    Last,
}

impl Motion {
    /// Where `key` leads on a trigger that keeps the keys while its list is
    /// open.
    pub(super) fn of_key(key: &str) -> Option<Self> {
        match key {
            "down" => Some(Self::Next),
            "up" => Some(Self::Previous),
            "home" | "pageup" => Some(Self::First),
            "end" | "pagedown" => Some(Self::Last),
            _ => None,
        }
    }
}

pub(super) fn typeahead_match(
    items: &[FlatOption],
    current: Option<usize>,
    state: &SelectorState,
    typed: &str,
) -> Option<usize> {
    state.typed.find(typed, items.len(), current, |i| {
        (!items[i].disabled).then_some(items[i].label.as_ref())
    })
}

/// Computes the trigger's line height and block padding, matching `Selector.tsx`.
pub(super) fn trigger_metrics(
    variant: SelectorVariant,
    size: ElementSize,
    t: &Tokens,
    themed: &ComponentStyle<'_>,
    rem: f32,
) -> (f32, f32, [f32; 2]) {
    let size_el = size.element(t);
    let bw = t.size.border_width;
    let line_height = match variant {
        SelectorVariant::Input => t
            .space
            .s5
            .min((size_el - 2.0 * bw).max(1.5 * t.text.label.size))
            .max(MIN_TRIGGER_LINE_HEIGHT)
            .max(rem),
        SelectorVariant::Secondary | SelectorVariant::Ghost => {
            t.space.s5.max(MIN_TRIGGER_LINE_HEIGHT).max(rem)
        }
    };
    let default_block = ((size_el - line_height - 2.0 * bw) / 2.0).max(0.0);
    let pad_block = themed_padding_block(themed).unwrap_or([default_block; 2]);
    (size_el, line_height, pad_block)
}
/// Astryx's status variant for a trigger: borderless ones have no edge for a
/// message to attach to.
pub(super) fn resolve_status_variant(
    variant: SelectorVariant,
    chosen: Option<FieldStatusVariant>,
) -> FieldStatusVariant {
    match (variant, chosen) {
        (SelectorVariant::Input, chosen) => chosen.unwrap_or(FieldStatusVariant::Attached),
        (_, Some(FieldStatusVariant::Attached) | None) => FieldStatusVariant::Detached,
        (_, Some(chosen)) => chosen,
    }
}

/// The state a theme styles the trigger by.
pub(super) fn trigger_theme_props(
    variant: SelectorVariant,
    size: ElementSize,
    status: Option<InputStatusType>,
    disabled: bool,
    read_only: bool,
) -> Vec<(&'static str, &'static str)> {
    let mut props = vec![
        ("variant", variant.astryx_name()),
        ("size", size.astryx_name()),
    ];
    if let Some(status) = status {
        props.push(("status", status.astryx_name()));
    }
    if disabled {
        props.push(("disabled", "disabled"));
    }
    if read_only {
        props.push(("readonly", "readonly"));
    }
    props
}

/// Whether the list is open, and what the two components keep about it.
pub(super) struct Opening {
    pub(super) open: bool,
    pub(super) default_open: bool,
    pub(super) state: Rc<SelectorState>,
    pub(super) request: OpenChangeHandler,
    closed_now: bool,
}

impl Opening {
    /// Closes the list for good, and says so, when a field turning read-only
    /// is what hid it: it stays closed once the field is editable again.
    pub(super) fn closed_by_read_only(
        self,
        read_only: bool,
        window: &Window,
        cx: &mut App,
    ) -> Self {
        if read_only && self.closed_now {
            let request = self.request.clone();
            window.defer(cx, move |window, cx| request(&false, window, cx));
        }
        self
    }
}

/// Reads whether the list of `id` is open. When it has just closed, clears
/// the query and the highlight and gives focus back to what had it.
pub(super) fn track_open(
    id: &ElementId,
    controlled: Option<bool>,
    default_open: bool,
    can_open: bool,
    on_open_change: Option<OpenChangeHandler>,
    window: &mut Window,
    cx: &mut App,
) -> Opening {
    let default_open = default_open && can_open;
    let internal = window.use_keyed_state(named(id, "open"), cx, move |_, _| default_open);
    let open = can_open && controlled.unwrap_or(*internal.read(cx));
    let state = window
        .use_keyed_state(named(id, "state"), cx, |_, _| {
            Rc::new(SelectorState::default())
        })
        .read(cx)
        .clone();

    let was_open = state.was_open.replace(open);
    if !open && was_open {
        *state.query.borrow_mut() = SharedString::default();
        state.typed.clear();
        *state.said.borrow_mut() = None;
        state.highlighted.set(None);
        state.keyboard_highlight.set(false);
        state.inside.set(false);
        state.held.set(false);
    }

    let request: OpenChangeHandler = Rc::new(move |next: &bool, window, cx| {
        if *next && !can_open {
            return;
        }
        internal.update(cx, |open, _| *open = *next);
        if let Some(user) = &on_open_change {
            user(next, window, cx);
        }
        window.refresh();
    });
    Opening {
        open,
        default_open,
        state,
        request,
        closed_now: was_open && !open,
    }
}

/// The trigger's end: its status icon, or the chevron, which turns over
/// while the list is open. A read-only trigger has no list to show.
pub(super) fn trailing_icon(
    id: &ElementId,
    indicator_icon: Component,
    status: Option<&InputStatus>,
    status_variant: FieldStatusVariant,
    open: bool,
    read_only: bool,
    t: &Tokens,
    window: &mut Window,
    cx: &mut App,
) -> Option<Trailing> {
    if let Some(status) = status.filter(|_| status_variant != FieldStatusVariant::Detached) {
        let icons = &cx.theme().astryx().icons;
        let rem = f32::from(window.rem_size());
        let icon = status_icon(status.status_type(), t, icons, rem, false).into_any_element();
        let message = status
            .message_text()
            .filter(|_| status_variant == FieldStatusVariant::Tooltip);
        return Some(Trailing::Status(match message {
            Some(message) => status_button(
                named(id, "status-tooltip"),
                icon,
                status.status_type(),
                message,
                // Only a ComplexSelector's comes from `useInputStatusIcon`.
                if indicator_icon == Component::ComplexSelectorIndicatorIcon {
                    [t.radius.full, STATUS_RING_OFFSET]
                } else {
                    [t.radius.element, t.focus.outline_offset]
                },
                window,
                cx,
            ),
            None => icon,
        }));
    }
    if read_only {
        return None;
    }
    let degrees = turned(
        named(id, "chevron"),
        if open { 180.0 } else { 0.0 },
        window,
        cx,
    );
    let (chevron, color) = open_state_icon(
        indicator_icon,
        Glyph::ChevronDown,
        open,
        degrees,
        t,
        window,
        cx,
    );
    Some(Trailing::Chevron(chevron, color))
}

/// The icon of a control that opens a layer, turned by `degrees`, and its
/// color: 1rem and the secondary color, unless the theme's rules for
/// `target` say otherwise for an open or closed layer.
pub(super) fn open_state_icon(
    target: Component,
    glyph: Glyph,
    open: bool,
    degrees: f32,
    t: &Tokens,
    window: &Window,
    cx: &App,
) -> (Div, Color) {
    let props = [("state", if open { "expanded" } else { "collapsed" })];
    let tokens = cx.tokens();
    let style = tokens.component(target, &props);
    let color = style
        .color(Property::Color, t.color.icon_secondary)
        .unwrap_or(t.color.icon_secondary);
    let size = style
        .length(Property::FontSize)
        .unwrap_or(f32::from(window.rem_size()));
    let icon = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .child(current_color_icon(
            glyph.of(cx.theme().astryx().icons),
            size,
            degrees,
        ));
    (icon, color)
}

/// Draws the trigger's value, given the group fade and the fill it lies on
/// when it has to paint those itself.
pub(super) type TriggerContent = Box<dyn FnOnce(Option<(Fade, Color)>, &App) -> AnyElement>;

/// What ends the trigger.
pub(super) enum Trailing {
    Status(AnyElement),
    /// The chevron and its color.
    Chevron(Div, Color),
}

/// The closed control: a field's frame or a button's fill around the value,
/// with its icons.
pub(super) struct TriggerBox<'a> {
    pub(super) id: &'a ElementId,
    pub(super) label: SharedString,
    /// What it opens.
    pub(super) popup: HasPopup,
    /// Its help text, status message and disabled reason.
    pub(super) description: Option<SharedString>,
    pub(super) variant: SelectorVariant,
    pub(super) size: ElementSize,
    /// Whether taller content leaves the box its height (`MultiSelector`)
    /// or makes it grow (`Selector`).
    pub(super) fixed_height: bool,
    /// Whether an input trigger's frame is the plain field's, as in
    /// `ComplexSelector`: a status leaves its border alone, and keyboard
    /// focus outlines it.
    pub(super) plain_frame: bool,
    pub(super) status: Option<InputStatusType>,
    pub(super) disabled: bool,
    pub(super) can_open: bool,
    /// The value as screen readers say it; none while the placeholder shows.
    pub(super) value: Option<SharedString>,
    pub(super) loading: bool,
    /// What it reads out about the last choice.
    pub(super) said: Option<SharedString>,
    pub(super) open: bool,
    pub(super) required: bool,
    pub(super) leading: Option<AnyElement>,
    /// What the content says while there is no value.
    pub(super) placeholder: Option<SharedString>,
    /// The value or the placeholder.
    pub(super) content: TriggerContent,
    pub(super) clear: Option<AnyElement>,
    pub(super) trailing: Option<Trailing>,
    pub(super) themed: &'a ComponentStyle<'a>,
    pub(super) focus: &'a ControlFocus,
}

impl TriggerBox<'_> {
    pub(super) fn render(self, t: &Tokens, window: &mut Window, cx: &mut App) -> AnyElement {
        let Self {
            id,
            variant,
            size,
            disabled,
            can_open,
            value,
            themed,
            focus,
            ..
        } = self;
        let has_value = value.is_some();
        let rem = f32::from(window.rem_size());
        let group = hover_group("selector", id);
        let [pad_start, pad_end] = themed_padding_inline(themed).unwrap_or([t.space.s3; 2]);
        let (size_el, line_height, [pad_top, pad_bottom]) =
            trigger_metrics(variant, size, t, themed, rem);
        // `selectorTriggerRowStyles`: the size, or one line and the borders.
        let row_height = {
            let (_, line, _) = trigger_metrics(SelectorVariant::Input, size, t, themed, rem);
            size_el.max(line + 2.0 * t.size.border_width)
        };
        let states = ControlStates {
            disabled,
            busy: self.loading,
            required: self.required,
            read_only: !disabled && !can_open,
            invalid: self.status == Some(InputStatusType::Error),
        };
        let popup = self.popup;
        let button = mirror::Button::new(named(id, "trigger"))
            .role(Role::ComboBox)
            .track_focus(&focus.handle)
            .accessibility_label(self.label)
            .when_some(self.description, |this, description| {
                this.aria_description(description)
            })
            .aria_expanded(self.open)
            .when_some(self.placeholder.filter(|_| !has_value), |this, text| {
                this.aria_placeholder(text)
            })
            .aria(move |node| {
                states.write(node);
                node.set_has_popup(popup);
                if can_open {
                    node.add_action(Action::Click);
                }
                if let Some(value) = value {
                    node.set_value(value.to_string());
                }
            })
            .flex()
            .flex_1()
            .min_w_0()
            .justify_start()
            .items_center()
            .line_height(px(line_height))
            .when(can_open, |this| this.cursor_pointer());
        let content = self.content;
        let leading = self.leading.map(|icon| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(rem))
                .text_color(t.color.icon_secondary.hsla())
                .child(icon)
        });
        let spinner = self.loading.then(|| {
            Spinner::new(named(id, "spinner"))
                .size(SpinnerSize::Sm)
                .announced()
        });
        let frame = div()
            .id(named(id, "control"))
            .group(group.clone())
            .relative()
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .map(|this| {
                if self.fixed_height {
                    this.h(px(row_height))
                } else {
                    this.min_h(px(size_el))
                }
            })
            .font_stack(cx.theme().body_font())
            .text_size(px(t.text.label.size))
            .line_height(px(line_height))
            .when(can_open, |this| this.cursor_pointer())
            .children(self.said.map(|said| announcement(named(id, "said"), said)));

        // Astryx fades the whole trigger; GPUI paints what that shows for
        // the fill, border, value and chevron. Its other parts fade on
        // their own, as GPUI fades any element.
        let fade = disabled.then(|| Fade::new(0.5, cx));
        let apart = |part: AnyElement| {
            if disabled {
                div()
                    .flex()
                    .flex_none()
                    .opacity(0.5)
                    .child(part)
                    .into_any_element()
            } else {
                part
            }
        };

        if variant == SelectorVariant::Input {
            let surface = t.color.background_surface;
            let over_surface = |color| shown(fade, color, surface);
            let within = window
                .use_keyed_state(named(id, "within"), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone();
            let focused = shows_focus(&focus.handle, disabled, window)
                || (!disabled && within.contains_focused(window, cx));
            let status = self.status.filter(|_| !self.plain_frame);
            let field = FieldFrame::new(t, themed, status, focused, disabled);
            let bw = field.border_width;
            let ring = self
                .plain_frame
                .then(|| focus.ring(t, t.focus.outline_color, field.corners[0], 0.0))
                .flatten();
            let text_color = if has_value {
                t.color.text_primary
            } else {
                t.color.text_secondary
            };
            let frame = frame
                .w_full()
                .pt(px(bw + pad_top))
                .pb(px(bw + pad_bottom))
                .pl(px(bw + pad_start))
                .pr(px(bw + pad_end))
                .text_color(over_surface(text_color).hsla())
                .child(field.render(t, group))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap(px(t.space.s2))
                        .children(leading.map(|icon| apart(icon.into_any_element())))
                        .child(button.child(content(fade.map(|fade| (fade, surface)), cx)))
                        .children(spinner.map(|spinner| apart(spinner.into_any_element())))
                        .children(self.clear)
                        .children(self.trailing.map(|trailing| {
                            match trailing {
                                Trailing::Status(icon) => apart(icon),
                                Trailing::Chevron(icon, color) => icon
                                    .text_color(over_surface(color).hsla())
                                    .into_any_element(),
                            }
                        })),
                )
                .children(ring);
            return focus_within(&within, frame).into_any_element();
        }

        // A theme's color takes the placeholder too.
        let text_color = if has_value {
            t.color.text_primary
        } else {
            t.color.text_secondary
        };
        let text_color = themed
            .color(Property::Color, t.color.text_primary)
            .unwrap_or(text_color);
        let resting_bg = themed
            .color(Property::BackgroundColor, text_color)
            .unwrap_or(if variant == SelectorVariant::Secondary {
                t.color.neutral
            } else {
                Color::rgba(0)
            });
        let mut themed_box = ThemedBox::new(themed, t.radius.element, text_color, window);
        let bw = themed_box.border.0;
        let radius = themed_box.corners[0];
        // Astryx lays its overlay, a background image, over the theme's fill.
        let hovered = themed.state(":hover");
        let fill_in = |style: &ComponentStyle<'_>| {
            let fill = style.color(Property::BackgroundColor, text_color);
            fill.unwrap_or(resting_bg)
        };
        let hover_bg = t.color.overlay_hover.over(fill_in(&hovered));
        let active_bg = t
            .color
            .overlay_pressed
            .over(fill_in(&hovered.state(":active")));
        let over_fill = |color| shown(fade, color, resting_bg);
        themed_box.border.1 = over_fill(themed_box.border.1);
        let fill = fade.map_or(resting_bg, |fade| fade.color(resting_bg));
        frame
            .pt(px(pad_top))
            .pb(px(pad_bottom))
            .pl(px(pad_start))
            .pr(px(pad_end))
            .map(|this| themed_box.apply(this))
            .bg(fill.hsla())
            .font_weight(FontWeight(t.font.weight.medium))
            .text_color(over_fill(text_color).hsla())
            .when(can_open, |this| {
                this.hover(move |s| s.bg(hover_bg.hsla()))
                    .active(move |s| s.bg(active_bg.hsla()))
            })
            .children(leading.map(|icon| apart(icon.into_any_element())))
            .child(button.child(content(fade.map(|fade| (fade, resting_bg)), cx)))
            .children(spinner.map(|spinner| apart(spinner.into_any_element())))
            .children(self.clear)
            .children(self.trailing.map(|trailing| match trailing {
                Trailing::Status(icon) => apart(icon),
                Trailing::Chevron(icon, color) => {
                    icon.text_color(over_fill(color).hsla()).into_any_element()
                }
            }))
            .children(focus.ring(t, t.focus.outline_color, radius, bw))
            .into_any_element()
    }
}

/// Keeps a press or Enter on a `trigger` that opens nothing from GPUI Kit's
/// popover, which would move focus to its content before it learns that it
/// stays closed.
pub(super) fn hold_closed(trigger: Div, can_open: bool) -> Div {
    trigger.when(!can_open, |this| {
        this.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_action(|_: &Confirm, _, _| {})
    })
}

/// A trigger's value or placeholder on one line, cut with an ellipsis
/// where Chrome cuts it. The trigger tells screen readers of it.
pub(super) fn trigger_text(text: SharedString) -> AnyElement {
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .child(truncated_line(text).said_elsewhere())
        .into_any_element()
}

/// The search row at the top of the list (Astryx's `PanelSearchInput`): its
/// focus and the row.
pub(super) fn search_row(
    id: &ElementId,
    targets: Targets,
    label: SharedString,
    placeholder: SharedString,
    pad_inline: f32,
    state: &Rc<SelectorState>,
    t: &Tokens,
    window: &mut Window,
    cx: &mut App,
) -> (FocusHandle, AnyElement) {
    let _ = cx.tokens().component(targets.search, &[]);
    let traits = || TextEntryTraits {
        enter_key_hint: Some(EnterKeyHint::Search),
        auto_correct: Some(false),
        ..Default::default()
    };
    let slot = window.use_keyed_state(named(id, "search-slot"), cx, |window, cx| {
        EditorSlot::<InputState>::new(traits(), window, cx)
    });
    let query = state.query.borrow().clone();
    let state_change = state.clone();
    let sync = Sync {
        config: EngineConfig {
            placeholder,
            label: label.clone(),
            disabled: false,
            read_only: false,
            masked: false,
            rows: 1,
            search: None,
            right_to_left: crate::mirror::is_rtl(),
        },
        style: editor_style(t),
        paddings: Default::default(),
        value: query.clone(),
        handlers: Handlers {
            change: Some(Rc::new(move |next: &SharedString, window, _| {
                *state_change.query.borrow_mut() = next.clone();
                state_change.highlighted.set(None);
                window.refresh();
            })),
            ..Handlers::default()
        },
        traits: traits(),
        autofocus: false,
    };
    slot.update(cx, |slot, cx| slot.sync(sync, window, cx));
    let editor = slot.read(cx).editor.clone();
    let focus = editor.read(cx).focus_handle(cx);

    let icons = cx.theme().astryx().icons;
    let rem = f32::from(window.rem_size());
    let clear = (!query.is_empty()).then(|| {
        let clear_label = translate(
            cx,
            "@astryx.textInput.clearLabel",
            &[("label", label.into())],
        );
        let (state, focus) = (state.clone(), focus.clone());
        let search = focus.clone();
        let button = clear_button(
            named(id, "search-clear"),
            clear_label,
            move |window, cx| {
                *state.query.borrow_mut() = SharedString::default();
                state.highlighted.set(None);
                window.focus(&focus, cx);
                window.refresh();
            },
            t,
            window,
            cx,
        );
        div()
            .key_context(CLEAR_CONTEXT)
            .on_action(move |_: &ToSearch, window, cx| window.focus(&search, cx))
            // They press the button, and pick no option.
            .on_key_down(|event, _, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                }
            })
            .child(button)
    });
    let ring = is_focus_visible(&focus, window).then(|| gpui::BoxShadow {
        color: t.color.accent.hsla(),
        offset: gpui::point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(2.0),
        inset: true,
    });
    let row = div()
        .flex()
        .flex_col()
        .child(
            div().py(px(t.space.s1)).px(px(pad_inline)).child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s2))
                    .w_full()
                    .py(px(t.space.s1_5))
                    .px(px(t.space.s2))
                    .rounded(px(t.radius.element))
                    .when_some(ring, |this, ring| this.shadow(vec![ring]))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .size(px(rem))
                            .child(icon(
                                Glyph::Search.of(icons),
                                rem,
                                t.color.icon_secondary.hsla(),
                            )),
                    )
                    .child(
                        input_box(t.text.label.size, window, cx)
                            .when(!query.is_empty(), |this| {
                                this.key_context(QUERY_CONTEXT)
                                    .on_action(|_: &ToClear, window, cx| window.focus_next(cx))
                            })
                            .font_stack(cx.theme().body_font())
                            .type_style(&t.text.label)
                            .font_weight(FontWeight(t.font.weight.normal))
                            .child(slot.read(cx).with_menu(Input::new(&editor))),
                    )
                    .children(clear),
            ),
        )
        .child(Divider::horizontal())
        .into_any_element();
    (focus, row)
}

/// What the list says when it has no option to show.
pub(super) fn empty_row(
    targets: Targets,
    message: SharedString,
    t: &Tokens,
    cx: &App,
) -> AnyElement {
    let _ = cx.tokens().component(targets.empty_state, &[]);
    div()
        .p(px(t.space.s3))
        .flex()
        .justify_center()
        .font_stack(cx.theme().body_font())
        .type_style(&t.text.label)
        .font_weight(FontWeight(t.font.weight.normal))
        .text_color(t.color.text_secondary.hsla())
        .child(wrapped_text(message))
        .into_any_element()
}

pub(super) fn divider_row(t: &Tokens) -> AnyElement {
    div()
        .my(px(t.space.s1))
        .child(Divider::horizontal())
        .into_any_element()
}

/// A section's heading over its rows, in a group the heading names.
pub(super) fn section_group(
    id: ElementId,
    targets: Targets,
    title: Option<SharedString>,
    rows: Vec<AnyElement>,
    t: &Tokens,
    cx: &App,
) -> AnyElement {
    let _ = cx.tokens().component(targets.section_heading, &[]);
    div()
        .id(id)
        .role(Role::Group)
        .when_some(title.clone(), |this, title| this.aria_label(title))
        .flex()
        .flex_col()
        .when_some(title, |this, title| {
            this.child(
                div()
                    .py(px(t.space.s1))
                    .px(px(t.space.s2))
                    .font_stack(cx.theme().body_font())
                    .type_style(&t.text.supporting)
                    .font_weight(FontWeight(t.font.weight.normal))
                    .text_color(t.color.text_secondary.hsla())
                    .child(wrapped_text(title)),
            )
        })
        .children(rows)
        .into_any_element()
}

/// The surface under the trigger: the search row over the list.
pub(super) struct ListSurface {
    pub(super) id: ElementId,
    pub(super) label: SharedString,
    pub(super) search: Option<AnyElement>,
    pub(super) rows: Vec<AnyElement>,
    /// What a search found, read out as it changes.
    pub(super) results: Option<SharedString>,
    /// The option the keys are on, read out as they move: focus stays in the
    /// trigger or the search field.
    pub(super) highlighted: Option<SharedString>,
    pub(super) pad_inline: f32,
    pub(super) focus: FocusHandle,
    pub(super) placed: Placed,
    pub(super) gap: f32,
    pub(super) on_move: Rc<dyn Fn(Motion, &mut Window, &mut App)>,
    pub(super) on_key: Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>,
}

impl ListSurface {
    /// Draws the surface with `t`, the tokens as the popup's theme rules
    /// (`scoped`) set them.
    pub(super) fn render(
        self,
        t: &Tokens,
        scoped: Option<Rc<Tokens>>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let entering = entrance(self.id.clone(), true, self.gap, window, cx);
        let toward = toward(self.placed.side, cx);
        let trigger_width = self.placed.trigger_width(cx);
        let radius = t.radius.container;
        let viewport = window.viewport_size();
        let room = viewport.width - px(2.0 * t.space.s4);
        let max_h = px(MAX_HEIGHT).min(viewport.height - px(2.0 * t.space.s4));
        let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
            .into_iter()
            .partition(|shadow| shadow.inset);

        let options_id = named(&self.id, "options");
        let scroll = scroll_handle(&options_id, window, cx);
        let listbox = div()
            .id(options_id)
            .role(Role::ListBox)
            .aria_label(self.label)
            .flex()
            .flex_col()
            .min_h_0()
            .py(px(t.space.s1))
            .px(px(self.pad_inline))
            .max_h(max_h)
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .contain_scroll(&scroll)
            .children(self.rows)
            .show_scrollbar(&scroll);

        let said: Vec<_> = [
            ("said-results", self.results),
            ("said-option", self.highlighted),
        ]
        .into_iter()
        .filter_map(|(name, text)| Some(announcement(named(&self.id, name), text?)))
        .collect();
        let moves = |motion: Motion| {
            let on_move = self.on_move.clone();
            move |window: &mut Window, cx: &mut App| on_move(motion, window, cx)
        };
        let (next, previous, first, last) = (
            moves(Motion::Next),
            moves(Motion::Previous),
            moves(Motion::First),
            moves(Motion::Last),
        );
        let on_key = self.on_key;
        let panel = div()
            .id(named(&self.id, "panel"))
            .track_focus(&self.focus)
            .key_context(if self.search.is_some() {
                SEARCH_CONTEXT
            } else {
                LISTBOX_CONTEXT
            })
            .on_action(move |_: &SelectDown, window, cx| next(window, cx))
            .on_action(move |_: &SelectUp, window, cx| previous(window, cx))
            .on_action(move |_: &SelectFirst, window, cx| first(window, cx))
            .on_action(move |_: &SelectLast, window, cx| last(window, cx))
            .on_key_down(move |event, window, cx| on_key(event, window, cx))
            .flex()
            .flex_col()
            .children(said)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_h_0()
                    // A press between the rows or beside the search input
                    // keeps focus where the keys are read, instead of moving
                    // it to the panel.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .children(self.search)
                    .child(listbox),
            );

        let surface = div()
            .relative()
            .left(px(toward.0 * entering.step))
            .top(px(toward.1 * entering.step))
            .when(entering.opacity < 1.0, |this| {
                this.opacity(entering.opacity)
            })
            .flex()
            .flex_col()
            .rounded(px(radius))
            .bg(t.color.background_popover.hsla())
            .layer_text(t, window, cx)
            .max_w(room)
            .min_w(trigger_width.min(room))
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, [radius; 4], 0.0))
            })
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(0.0, [radius; 4]).shadow(inset))
            })
            .child(fade::publish_backdrop(
                t.color.background_popover,
                panel,
                cx,
            ))
            .child(self.placed.measure_layer());

        let step = (toward.0 * entering.step, toward.1 * entering.step);
        scope(scoped, self.placed.exactly(surface, step)).into_any_element()
    }
}

/// The field around the trigger: its label, description and status message,
/// and a disabled trigger's reason in a tooltip.
pub(super) fn field(
    id: &ElementId,
    field: Field,
    control: AnyElement,
    size: ElementSize,
    status: Option<InputStatus>,
    status_variant: FieldStatusVariant,
    disabled_message: Option<SharedString>,
    t: &Tokens,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let overlap = size.element(t) / 2.0;
    let said = status.as_ref().and_then(|status| status.said(id));
    let status = status.and_then(|status| match status_variant {
        FieldStatusVariant::Attached => status.attached(overlap),
        FieldStatusVariant::Detached => status.detached(),
        FieldStatusVariant::Tooltip => None,
    });
    let control = match disabled_message {
        Some(message) => Tooltip::new(named(id, "disabled-message"), control)
            .content(message)
            .trigger_style(gpui::StyleRefinement::default().flex().flex_col())
            .into_any_element(),
        None => control,
    };
    Field {
        status,
        said,
        ..field
    }
    .render(id, control, window, cx)
    .into_any_element()
}
