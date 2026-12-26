//! A [`Selector`](super::Selector)'s options: how keys and the pointer choose
//! among them, and their rows in the open list.

use std::rc::Rc;

use asterism_tokens::{Component, Tokens};
use gpui::{
    AnyElement, App, ElementId, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent,
    MouseButton, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, prelude::FluentBuilder as _, px,
};

use crate::{
    AsterismStyled as _,
    aria::Aria,
    mirror::div,
    scope::scoped_tokens,
    theme::{ActiveTheme as _, ColorExt as _},
};

use super::{
    AstryxValue as _, ElementSize,
    focus::on_own_keys,
    icon::{Glyph, icon},
    selector::{
        RenderOption, SelectHandler, SelectorEntry, SelectorIndicatorPosition, SelectorOption,
        TARGETS,
    },
    selector_field::{
        ClearHandler, FlatOption, Motion, OpenChangeHandler, OpenMode, SelectorState, divider_row,
        find_opening_index, matches_query, named, section_group, step_highlight, typeahead_match,
    },
    type_to_select::printable_char,
};

/// What choosing an option takes, from the trigger's keys, the list's or a
/// row.
pub(super) struct Picker {
    pub(super) open: bool,
    pub(super) can_open: bool,
    pub(super) has_search: bool,
    pub(super) has_clear: bool,
    pub(super) value: Option<SharedString>,
    pub(super) on_change: Option<SelectHandler>,
    pub(super) on_clear: Option<ClearHandler>,
    pub(super) request: OpenChangeHandler,
    pub(super) state: Rc<SelectorState>,
}

impl Picker {
    fn change(&self, value: &SharedString, window: &mut Window, cx: &mut App) {
        if let Some(on_change) = &self.on_change {
            on_change(value, window, cx);
        }
    }

    fn choose(&self, value: &SharedString, window: &mut Window, cx: &mut App) {
        self.change(value, window, cx);
        self.close(window, cx);
    }

    fn close(&self, window: &mut Window, cx: &mut App) {
        (self.request)(&false, window, cx);
    }

    /// Opens the list, `mode` saying which option it starts on.
    pub(super) fn open_by(&self, mode: OpenMode, window: &mut Window, cx: &mut App) {
        self.state.open_mode.set(Some(mode));
        (self.request)(&true, window, cx);
    }

    pub(super) fn clear(&self, window: &mut Window, cx: &mut App) {
        self.state.typed.clear();
        if let Some(on_clear) = &self.on_clear {
            on_clear(&(), window, cx);
        }
    }

    /// Highlights the option `motion` leads to.
    pub(super) fn step(&self, items: &[FlatOption], motion: Motion, window: &mut Window) {
        let next = step_highlight(items, self.state.highlighted.get(), motion);
        self.state.highlight_by_key(next, window);
    }

    /// Highlights the option whose label starts with what is being typed. A
    /// key that leads to none goes on to other listeners.
    fn on_typed(
        &self,
        items: &[FlatOption],
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut App,
    ) {
        let state = &self.state;
        let found = printable_char(event)
            .and_then(|typed| typeahead_match(items, state.highlighted.get(), state, typed));
        if found.is_some() {
            state.highlight_by_key(found, window);
            cx.stop_propagation();
        }
    }

    fn highlighted<'a>(&self, items: &'a [FlatOption]) -> Option<&'a SharedString> {
        let item = items.get(self.state.highlighted.get()?)?;
        (!item.disabled).then_some(&item.value)
    }

    /// Highlights the option the list opens on.
    pub(super) fn start(&self, items: &[FlatOption]) {
        let mode = self.state.open_mode.take();
        let by_key = matches!(mode, Some(OpenMode::KeyboardFirst | OpenMode::KeyboardLast));
        let index = if by_key || (mode == Some(OpenMode::Pointer) && !self.has_search) {
            let from_end = mode == Some(OpenMode::KeyboardLast);
            find_opening_index(items, self.value.as_ref(), from_end)
        } else {
            None
        };
        self.state.highlighted.set(index);
        self.state.keyboard_highlight.set(by_key);
    }

    /// A key on the trigger. Closed, it opens the list, clears or types to an
    /// option; open without a search field, it keeps focus and moves through
    /// the list (Astryx's combobox model).
    pub(super) fn on_trigger_key(
        &self,
        items: &[FlatOption],
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut App,
    ) {
        if !self.can_open || on_own_keys(window) {
            return;
        }
        let key = event.keystroke.key.as_str();
        if key == "escape" && self.open {
            self.close(window, cx);
            cx.stop_propagation();
            return;
        }
        let modifiers = &event.keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        if !self.open {
            self.on_closed_key(items, event, window, cx);
        } else if !self.has_search {
            if let Some(motion) = Motion::of_key(key) {
                self.step(items, motion, window);
                cx.stop_propagation();
            } else if matches!(key, "enter" | "space") {
                self.choose_highlighted(items, window, cx);
            } else {
                self.on_typed(items, event, window, cx);
            }
        }
    }

    fn on_closed_key(
        &self,
        items: &[FlatOption],
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut App,
    ) {
        match event.keystroke.key.as_str() {
            "down" => self.open_by(OpenMode::KeyboardFirst, window, cx),
            "up" => self.open_by(OpenMode::KeyboardLast, window, cx),
            "backspace" | "delete" if self.has_clear && self.value.is_some() => {
                self.clear(window, cx);
            }
            _ => {
                let Some(typed) = printable_char(event) else {
                    return;
                };
                if self.has_search {
                    let query = format!("{}{typed}", self.state.query.borrow());
                    *self.state.query.borrow_mut() = query.into();
                    self.open_by(OpenMode::KeyboardFirst, window, cx);
                } else {
                    let selected = self
                        .value
                        .as_ref()
                        .and_then(|value| items.iter().position(|item| item.value == *value));
                    let Some(index) = typeahead_match(items, selected, &self.state, typed) else {
                        return;
                    };
                    let next = &items[index];
                    if self.on_change.is_some() && self.value.as_ref() != Some(&next.value) {
                        self.change(&next.value, window, cx);
                        *self.state.said.borrow_mut() = Some(next.label.clone());
                        window.refresh();
                    }
                }
            }
        }
        cx.stop_propagation();
    }

    /// Enter or Space on the trigger of a list that has no search field:
    /// picks the highlighted option, if any, and closes.
    fn choose_highlighted(&self, items: &[FlatOption], window: &mut Window, cx: &mut App) {
        if let Some(value) = self.highlighted(items) {
            self.change(value, window, cx);
        }
        self.close(window, cx);
        cx.stop_propagation();
    }

    /// The trigger's press by Enter or Space, before the button's own.
    pub(super) fn on_confirm(&self, items: &[FlatOption], window: &mut Window, cx: &mut App) {
        if self.can_open && !self.open {
            // The press goes on to the button, which opens the list.
            self.state.open_mode.set(Some(OpenMode::KeyboardFirst));
        } else if self.open && !self.has_search {
            self.choose_highlighted(items, window, cx);
        }
    }

    /// A key in the open list, `items` being the options it shows.
    pub(super) fn on_list_key(
        &self,
        items: &[FlatOption],
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut App,
    ) {
        let key = event.keystroke.key.as_str();
        if key == "enter" || (!self.has_search && key == "space") {
            if let Some(value) = self.highlighted(items) {
                self.choose(value, window, cx);
            }
            cx.stop_propagation();
        } else if !self.has_search {
            self.on_typed(items, event, window, cx);
        }
    }
}

/// The rows of an open list.
pub(super) struct OptionList {
    pub(super) id: ElementId,
    pub(super) size: ElementSize,
    pub(super) indicator_position: SelectorIndicatorPosition,
    pub(super) render: Option<RenderOption>,
    pub(super) picker: Rc<Picker>,
}

impl OptionList {
    /// The rows of the `entries` that match `query`, which is in lower case.
    pub(super) fn rows(
        &self,
        entries: Vec<SelectorEntry>,
        query: &str,
        t: &Tokens,
        cx: &App,
    ) -> Vec<AnyElement> {
        let searching = !query.is_empty();
        let matches = |option: &SelectorOption| {
            !searching || matches_query(&option.label.to_lowercase(), query)
        };
        let mut index = 0;
        let mut row = |option| {
            let row = self.row(index, option).into_any_element();
            index += 1;
            row
        };
        let mut rows = Vec::new();
        let mut sections = 0;
        for entry in entries {
            match entry {
                SelectorEntry::Divider if searching => {}
                SelectorEntry::Divider => rows.push(divider_row(t)),
                SelectorEntry::Option(option) => {
                    if matches(&option) {
                        rows.push(row(option));
                    }
                }
                SelectorEntry::Section(section) => {
                    let options: Vec<AnyElement> = section
                        .options
                        .into_iter()
                        .filter(&matches)
                        .map(&mut row)
                        .collect();
                    if !options.is_empty() {
                        sections += 1;
                        let id = named(&self.id, &format!("section-{sections}"));
                        rows.push(section_group(id, TARGETS, section.title, options, t, cx));
                    }
                }
            }
        }
        rows
    }

    fn row(&self, index: usize, option: SelectorOption) -> OptionRow {
        let state = &self.picker.state;
        let highlighted = state.highlighted.get() == Some(index);
        OptionRow {
            id: named(&self.id, &format!("opt-{index}")),
            index,
            selected: self.picker.value.as_ref() == Some(&option.value),
            option,
            render: self.render.clone(),
            size: self.size,
            indicator_position: self.indicator_position,
            highlighted,
            ring: highlighted && state.keyboard_highlight.get(),
            picker: self.picker.clone(),
        }
    }
}

#[derive(IntoElement)]
struct OptionRow {
    id: ElementId,
    index: usize,
    option: SelectorOption,
    /// Draws the option in place of its own content.
    render: Option<RenderOption>,
    size: ElementSize,
    indicator_position: SelectorIndicatorPosition,
    selected: bool,
    highlighted: bool,
    /// Whether the highlight came from the keyboard, which draws a ring.
    ring: bool,
    picker: Rc<Picker>,
}

impl RenderOnce for OptionRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let mut props = vec![("size", self.size.astryx_name())];
        if self.highlighted {
            props.push(("highlighted", "highlighted"));
        }
        if self.selected {
            props.push(("selected", "selected"));
        }
        if self.option.disabled {
            props.push(("disabled", "disabled"));
        }
        let t = scoped_tokens(&base, Component::SelectorOptionRow, &props, cx)
            .unwrap_or_else(|| base.clone());
        let _ = base.component(Component::SelectorOption, &[]);
        let _ = base.component(Component::SelectorCheck, &[]);
        let icons = &cx.theme().astryx().icons;
        let rem = f32::from(window.rem_size());
        let block = match self.size {
            ElementSize::Sm => t.space.s1,
            ElementSize::Md => t.space.s1_5,
            ElementSize::Lg => t.space.s2,
        };
        let radius = t.radius.element;
        let disabled = self.option.disabled;
        let Self { index, picker, .. } = self;

        let mark = self.selected.then(|| {
            let check_color = if disabled {
                t.color.icon_disabled
            } else {
                t.color.accent
            };
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .min_w(px(rem))
                .child(icon(Glyph::Check.of(icons), rem, check_color.hsla()))
        });

        let weight = if self.selected {
            t.font.weight.medium
        } else {
            t.font.weight.normal
        };
        let value = self.option.value.clone();
        let label = self.option.label.clone();
        let description = self.option.description.clone();
        let content = match self.render {
            Some(render) => div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(t.space.s2))
                .type_style(&t.text.label)
                .font_weight(FontWeight(weight))
                .text_color(t.color.text_primary.hsla())
                .child(render(&self.option, window, cx)),
            None => self.option.content(weight, &t, icons, rem),
        };

        let ring = self.ring.then(|| {
            div()
                .absolute()
                .inset_0()
                .rounded(px(radius))
                .border(px(t.focus.outline_width))
                .border_color(t.focus.outline_color.hsla())
        });

        div()
            .id(self.id)
            .role(Role::ListBoxOption)
            .aria_label(label)
            .when_some(description, |this, description| {
                this.aria_description(description)
            })
            .aria_selected(self.selected)
            .when(disabled, Aria::aria_disabled)
            .relative()
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .w_full()
            .py(px(block))
            .px(px(t.space.s2))
            .rounded(px(radius))
            .font_stack(cx.theme().body_font())
            .when(self.highlighted, |this| {
                this.bg(t.color.overlay_hover.hsla())
            })
            .when(disabled, |this| this.opacity(0.5))
            .when(!disabled, |this| {
                let state = picker.state.clone();
                this.cursor_pointer()
                    .on_mouse_move(move |_, window, _| state.highlight_by_pointer(index, window))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| picker.choose(&value, window, cx))
            })
            .map(|this| match self.indicator_position {
                SelectorIndicatorPosition::Start => this.children(mark).child(content),
                SelectorIndicatorPosition::End => this
                    .child(content)
                    .children(mark.map(|mark| mark.ml_auto())),
            })
            .children(ring)
    }
}
