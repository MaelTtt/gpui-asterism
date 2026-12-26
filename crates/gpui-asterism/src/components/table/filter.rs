//! Astryx's table filtering (`useTableFiltering`): a control per filtered
//! column, in a popover behind a funnel in the header or inline under the
//! header's label. The table only shows the controls; the caller keeps the
//! filter values and filters its own rows.

use std::rc::Rc;

use asterism_tokens::Tokens;
use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, Window, prelude::FluentBuilder as _, px,
};

use crate::mirror::div;
use gpui::accesskit::HasPopup;

use crate::components::{
    Button, ButtonVariant, ElementSize, MultiSelector, NumberInput, Popover, PopoverAlignment,
    PopoverPlacement, Selector, SelectorOption, TextInput,
    focus::ControlFocus,
    icon::{Glyph, current_color_icon},
};
use crate::{
    i18n::{MessageArg, translate},
    styled::AsterismStyled as _,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The control a filtered column shows, by the kind of value it filters
/// on (the value type of Astryx's PowerSearch operator).
#[derive(Clone, Debug, PartialEq)]
pub enum TableFilter {
    /// A text field (`string`).
    Text,
    /// A number field (`integer` or `float`): `integer` steps by one.
    Number {
        min: Option<f64>,
        max: Option<f64>,
        integer: bool,
    },
    /// A selector with one option per `(value, label)` pair (`enum`).
    Choice(Vec<(SharedString, SharedString)>),
    /// A multi-selector with one option per `(value, label)` pair
    /// (`enum_list`).
    Choices(Vec<(SharedString, SharedString)>),
}

impl TableFilter {
    /// Filters on text.
    #[must_use]
    pub fn text() -> Self {
        Self::Text
    }

    /// Filters on a whole number, stepping by one.
    #[must_use]
    pub fn integer() -> Self {
        Self::Number {
            min: None,
            max: None,
            integer: true,
        }
    }

    /// Filters on any number.
    #[must_use]
    pub fn float() -> Self {
        Self::Number {
            min: None,
            max: None,
            integer: false,
        }
    }

    /// Filters on one of `options`, each a `(value, label)` pair.
    #[must_use]
    pub fn choice<V: Into<SharedString>, L: Into<SharedString>>(
        options: impl IntoIterator<Item = (V, L)>,
    ) -> Self {
        Self::Choice(pairs(options))
    }

    /// Filters on any of `options`, each a `(value, label)` pair.
    #[must_use]
    pub fn choices<V: Into<SharedString>, L: Into<SharedString>>(
        options: impl IntoIterator<Item = (V, L)>,
    ) -> Self {
        Self::Choices(pairs(options))
    }

    /// The smallest number a number filter takes; no effect on others.
    #[must_use]
    pub fn min(mut self, value: f64) -> Self {
        if let Self::Number { min, .. } = &mut self {
            *min = Some(value);
        }
        self
    }

    /// The largest number a number filter takes; no effect on others.
    #[must_use]
    pub fn max(mut self, value: f64) -> Self {
        if let Self::Number { max, .. } = &mut self {
            *max = Some(value);
        }
        self
    }
}

fn pairs<V: Into<SharedString>, L: Into<SharedString>>(
    options: impl IntoIterator<Item = (V, L)>,
) -> Vec<(SharedString, SharedString)> {
    options
        .into_iter()
        .map(|(value, label)| (value.into(), label.into()))
        .collect()
}

/// A column's filter value: text (a choice's value too), a number, or the
/// values of several choices.
#[derive(Clone, Debug, PartialEq)]
pub enum TableFilterValue {
    Text(SharedString),
    Number(f64),
    Choices(Vec<SharedString>),
}

impl From<&str> for TableFilterValue {
    fn from(text: &str) -> Self {
        Self::Text(SharedString::from(text.to_owned()))
    }
}

impl From<SharedString> for TableFilterValue {
    fn from(text: SharedString) -> Self {
        Self::Text(text)
    }
}

impl From<Vec<SharedString>> for TableFilterValue {
    fn from(choices: Vec<SharedString>) -> Self {
        Self::Choices(choices)
    }
}

impl From<f64> for TableFilterValue {
    fn from(number: f64) -> Self {
        Self::Number(number)
    }
}

/// Where a table shows its filter controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TableFilterVariant {
    /// A funnel after the header's label opens the control in a popover,
    /// which applies its value only on "Apply".
    #[default]
    Popover,
    /// The control under the header's label, applying as it changes.
    Inline,
    /// As `Inline`, with a shorter placeholder under unfiltered columns.
    InlineCompact,
}

crate::components::astryx_values!(TableFilterVariant {
    Popover => "popover",
    Inline => "inline",
    InlineCompact => "inline-compact",
});

pub(crate) type FilterHandler =
    Rc<dyn Fn(&(SharedString, Option<TableFilterValue>), &mut Window, &mut App)>;
type ValueSink = Rc<dyn Fn(Option<TableFilterValue>, &mut Window, &mut App)>;

/// The popover content's width (`popoverContent` in `useTableFiltering.tsx`).
const POPOVER_CONTENT_WIDTH: f32 = 240.0;
/// The funnel's resting opacity until the header is hovered (`triggerInactive`).
const TRIGGER_INACTIVE_OPACITY: f32 = 0.35;
/// An unfiltered column's placeholder heights under inline filters
/// (`placeholder`, `placeholderCompact`).
const PLACEHOLDER_HEIGHT: f32 = 32.0;
const PLACEHOLDER_COMPACT_HEIGHT: f32 = 28.0;

/// One filtered column, as the table hands it to a slot.
pub(crate) struct FilterColumn<'a> {
    pub(crate) id: ElementId,
    pub(crate) key: SharedString,
    pub(crate) header: SharedString,
    pub(crate) filter: &'a TableFilter,
    pub(crate) value: Option<TableFilterValue>,
    pub(crate) on_change: Option<FilterHandler>,
}

impl FilterColumn<'_> {
    fn sink(&self) -> ValueSink {
        let (key, handler) = (self.key.clone(), self.on_change.clone());
        Rc::new(move |value, window, cx| {
            if let Some(handler) = &handler {
                handler(&(key.clone(), value), window, cx);
            }
        })
    }
}

/// The control for `filter` holding `value`, reporting through `sink`.
fn control(
    id: ElementId,
    header: &SharedString,
    filter: &TableFilter,
    value: Option<&TableFilterValue>,
    size: ElementSize,
    has_clear: bool,
    sink: ValueSink,
    cx: &mut App,
) -> AnyElement {
    let label = translate(
        cx,
        "@astryx.tableFiltering.filterByColumn",
        &[("header", MessageArg::from(header.clone()))],
    );
    match filter {
        TableFilter::Text => {
            let text = match value {
                Some(TableFilterValue::Text(text)) => text.clone(),
                _ => SharedString::default(),
            };
            TextInput::new(id, label.clone())
                .label_hidden(true)
                .value(text)
                .placeholder(label)
                .size(size)
                .has_clear(has_clear)
                .on_change(move |text, window, cx| {
                    let next = (!text.is_empty()).then(|| TableFilterValue::Text(text.clone()));
                    sink(next, window, cx);
                })
                .into_any_element()
        }
        TableFilter::Number { min, max, integer } => {
            let number = match value {
                Some(TableFilterValue::Number(number)) => Some(*number),
                _ => None,
            };
            NumberInput::new(id, label.clone())
                .label_hidden(true)
                .value(number)
                .placeholder(label)
                .min(*min)
                .max(*max)
                .step(integer.then_some(1.0))
                .size(size)
                .has_clear(has_clear)
                .live(true)
                .on_change(move |number, window, cx| {
                    sink(number.map(TableFilterValue::Number), window, cx);
                })
                .into_any_element()
        }
        TableFilter::Choice(options) => {
            let chosen = match value {
                Some(TableFilterValue::Text(text)) if !text.is_empty() => Some(text.clone()),
                _ => None,
            };
            let clear_sink = sink.clone();
            Selector::new(id, label)
                .label_hidden(true)
                .options(
                    options
                        .iter()
                        .map(|(value, label)| SelectorOption::new(value.clone(), label.clone())),
                )
                .when_some(chosen, Selector::value)
                .placeholder(translate(cx, "@astryx.table.filter.allPlaceholder", &[]))
                .size(size)
                .has_clear(has_clear)
                .on_change(move |value, window, cx| {
                    let next = (!value.is_empty()).then(|| TableFilterValue::Text(value.clone()));
                    sink(next, window, cx);
                })
                .on_clear(move |_, window, cx| clear_sink(None, window, cx))
                .into_any_element()
        }
        TableFilter::Choices(options) => {
            let chosen = match value {
                Some(TableFilterValue::Choices(values)) => values.clone(),
                _ => Vec::new(),
            };
            MultiSelector::new(id, label)
                .label_hidden(true)
                .options(
                    options
                        .iter()
                        .map(|(value, label)| SelectorOption::new(value.clone(), label.clone())),
                )
                .value(chosen)
                .placeholder(translate(cx, "@astryx.table.filter.allPlaceholder", &[]))
                .size(size)
                .has_select_all(true)
                .has_clear(has_clear)
                .on_change(move |values, window, cx| {
                    let next =
                        (!values.is_empty()).then(|| TableFilterValue::Choices(values.to_vec()));
                    sink(next, window, cx);
                })
                .into_any_element()
        }
    }
}

/// An inline filter slot under a header's label: the column's control, or
/// for a column without a filter a blank as tall as one, so every header
/// lines up (`InlineFilterSlot`).
pub(crate) fn inline_slot(
    column: Option<FilterColumn<'_>>,
    compact: bool,
    t: &Tokens,
    cx: &mut App,
) -> AnyElement {
    let content = match column {
        Some(column) => {
            let sink = column.sink();
            control(
                (column.id, "filter").into(),
                &column.header,
                column.filter,
                column.value.as_ref(),
                ElementSize::Sm,
                true,
                sink,
                cx,
            )
        }
        None => div()
            .h(px(if compact {
                PLACEHOLDER_COMPACT_HEIGHT
            } else {
                PLACEHOLDER_HEIGHT
            }))
            .into_any_element(),
    };
    div()
        .flex()
        .flex_col()
        .gap(px(t.space.s1))
        .mt(px(t.space.s1))
        .min_w_0()
        .child(content)
        .into_any_element()
}

/// What a popover filter keeps while it is open: the value it applies.
#[derive(Default)]
struct PopoverDraft {
    open: bool,
    value: Option<TableFilterValue>,
}

/// The funnel after a header's label that opens the column's control in a
/// popover. The control edits a draft, which "Apply" reports and "Reset"
/// clears (`PopoverFilterTrigger`). `hover_group` is the header cell's,
/// whose hover shows the resting funnel at full strength.
pub(crate) fn popover_trigger(
    column: FilterColumn<'_>,
    hover_group: SharedString,
    t: &Tokens,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let draft = window.use_keyed_state((column.id.clone(), "filter-draft"), cx, |_, _| {
        PopoverDraft::default()
    });
    let open = draft.read(cx).open;
    let has_value = column.value.is_some();
    let sink = column.sink();
    let label = translate(
        cx,
        "@astryx.tableFiltering.filterByColumn",
        &[("header", MessageArg::from(column.header.clone()))],
    );

    let trigger_id: ElementId = (column.id.clone(), "filter-trigger").into();
    // The Button's own focus, read to show the resting trigger in full while
    // it has a visible ring.
    let focus_visible = ControlFocus::new(&trigger_id, false, window, cx).visible;
    let icons = &cx.theme().astryx().icons;
    let rem = f32::from(window.rem_size());
    let color = if has_value {
        t.color.accent
    } else {
        t.color.icon_secondary
    };
    // Astryx's trigger: a ghost `sm` IconButton in a 1.25rem box
    // (`tableHeaderControl.stylex.ts`). The popover toggles on its press.
    let side = rem * 1.25;
    let trigger = div()
        .flex()
        .flex_none()
        .when(!has_value && !focus_visible, |this| {
            this.opacity(TRIGGER_INACTIVE_OPACITY)
                .group_hover(hover_group, |style| style.opacity(1.0))
        })
        .child(
            Button::new(trigger_id, label)
                .variant(ButtonVariant::Ghost)
                .size(ElementSize::Sm)
                .icon_only(true)
                .icon(
                    div()
                        .flex()
                        .text_color(color.hsla())
                        .child(current_color_icon(Glyph::Funnel.of(icons), rem, 0.0)),
                )
                .opens(HasPopup::Dialog, open)
                .w(px(side))
                .h(px(side)),
        );

    let content = open.then(|| {
        let draft_value = draft.read(cx).value.clone();
        let set_draft: ValueSink = Rc::new({
            let draft = draft.clone();
            move |value, _, cx| {
                draft.update(cx, |draft, cx| {
                    draft.value = value;
                    cx.notify();
                });
            }
        });
        let close = {
            let draft = draft.clone();
            move |cx: &mut App| {
                draft.update(cx, |draft, cx| {
                    draft.open = false;
                    cx.notify();
                });
            }
        };
        let apply = {
            let (draft, sink, close) = (draft.clone(), sink.clone(), close.clone());
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                let value = draft.read(cx).value.clone();
                sink(value, window, cx);
                close(cx);
            }
        };
        let reset = {
            let sink = sink.clone();
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                sink(None, window, cx);
                close(cx);
            }
        };
        // Astryx's layer portals out of the table (a `tr` cannot host it), so
        // its content takes the page's text style, not the header's.
        div()
            .w(px(POPOVER_CONTENT_WIDTH))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .text_color(t.color.text_primary.hsla())
            .child(control(
                (column.id.clone(), "filter").into(),
                &column.header,
                column.filter,
                draft_value.as_ref(),
                ElementSize::Md,
                false,
                set_draft,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .gap(px(t.space.s2))
                    .mt(px(t.space.s2))
                    .child(
                        Button::new(
                            (column.id.clone(), "filter-reset"),
                            translate(cx, "@astryx.table.filter.reset", &[]),
                        )
                        .variant(ButtonVariant::Ghost)
                        .size(ElementSize::Sm)
                        .on_click(reset),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new(
                            (column.id.clone(), "filter-apply"),
                            translate(cx, "@astryx.table.filter.apply", &[]),
                        )
                        .variant(ButtonVariant::Primary)
                        .size(ElementSize::Sm)
                        .on_click(apply),
                    ),
            )
    });

    let current = column.value.clone();
    div()
        .flex()
        .flex_none()
        .items_center()
        .child(
            Popover::new((column.id, "filter-popover"), trigger)
                .placement(PopoverPlacement::Below)
                .alignment(PopoverAlignment::Start)
                .open(open)
                .on_open_change(move |&next, window, cx| {
                    draft.update(cx, |draft, cx| {
                        if next {
                            draft.value.clone_from(&current);
                        }
                        draft.open = next;
                        cx.notify();
                    });
                    window.refresh();
                })
                .when_some(content, Popover::content),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_builders() {
        assert_eq!(TableFilter::text(), TableFilter::Text);
        assert_eq!(
            TableFilter::integer().min(0.0).max(10.0),
            TableFilter::Number {
                min: Some(0.0),
                max: Some(10.0),
                integer: true,
            }
        );
        assert_eq!(
            TableFilter::float(),
            TableFilter::Number {
                min: None,
                max: None,
                integer: false,
            }
        );
        assert_eq!(TableFilter::text().min(1.0), TableFilter::Text);
        assert_eq!(
            TableFilter::choice([("paid", "Paid")]),
            TableFilter::Choice(vec![("paid".into(), "Paid".into())])
        );
        assert_eq!(
            TableFilter::choices([("paid", "Paid")]),
            TableFilter::Choices(vec![("paid".into(), "Paid".into())])
        );
        assert_eq!(
            TableFilterValue::from(vec![SharedString::from("a")]),
            TableFilterValue::Choices(vec!["a".into()])
        );
        assert_eq!(
            TableFilterValue::from("a"),
            TableFilterValue::Text("a".into())
        );
        assert_eq!(TableFilterValue::from(2.0), TableFilterValue::Number(2.0));
        assert_eq!(TableFilterVariant::default(), TableFilterVariant::Popover);
    }
}
