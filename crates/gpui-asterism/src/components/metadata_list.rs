//! Astryx's `MetadataList` and `MetadataListItem`: labeled values, side by
//! side or stacked, in one or more columns, with an optional show more
//! toggle.

use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};

use asterism_tokens::{Component, Tokens};
use gpui::{
    AbsoluteLength, AnyElement, App, Axis, Bounds, CursorStyle, ElementId, FontWeight, IntoElement,
    ParentElement, Pixels, RenderOnce, SharedString, Size, Styled, TextStyle, Window,
    prelude::FluentBuilder as _, px,
};

use crate::mirror::{self, Div, div};

use super::{
    AstryxValue as _, astryx_values,
    chrome_line::ChromeLine,
    focus::ControlFocus,
    wrapped_text::{WrappedText, exact_line, read_content, wrapped_text},
};
use crate::{
    AsterismStyled as _,
    aria::read_id,
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// How a [`MetadataList`] lays its items out in columns, as Astryx's
/// `columns`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MetadataListColumns {
    /// One column.
    #[default]
    Single,
    /// As many columns at least 280 pixels wide as fit.
    Multi,
    /// This many equal columns.
    Count(u16),
}

impl MetadataListColumns {
    /// Astryx's name for the setting, as its theme rules select it.
    #[must_use]
    pub fn astryx_name(self) -> SharedString {
        match self {
            Self::Single => "single".into(),
            Self::Multi => "multi".into(),
            Self::Count(n) => n.to_string().into(),
        }
    }

    fn multiple(self) -> bool {
        match self {
            Self::Single => false,
            Self::Multi => true,
            Self::Count(n) => n > 1,
        }
    }
}

/// Where a [`MetadataList`] puts each label: at the start of its value or
/// above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetadataLabelPosition {
    Start,
    Top,
}

astryx_values!(MetadataLabelPosition { Start => "start", Top => "top" });

/// The narrowest column a multi-column list fills (Astryx's
/// `minmax(280px, 1fr)` tracks).
const MULTI_MIN_COLUMN: f32 = 280.0;
/// A side label's and its value's least height (`minHeight: 24` in
/// Astryx's `MetadataListItem.tsx`).
const SIDE_MIN_HEIGHT: f32 = 24.0;

/// One labeled value in a [`MetadataList`], as Astryx's
/// `MetadataListItem`: its children are the value.
pub struct MetadataListItem {
    label: SharedString,
    icon: Option<AnyElement>,
    value: Vec<AnyElement>,
}

impl MetadataListItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            value: Vec::new(),
        }
    }

    /// An icon before the label.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }
}

impl ParentElement for MetadataListItem {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.value.extend(elements);
    }
}

/// What a list measured in its last frame: each item's icon size, which
/// Astryx's `auto` label tracks and baseline alignment take in (GPUI's grid
/// has only equal tracks and no baselines), and the width it had to fill.
#[derive(Default)]
struct Measures {
    icons: RefCell<HashMap<usize, Size<Pixels>>>,
    width: RefCell<f32>,
}

/// A read-only list of labeled values, as Astryx's `MetadataList`. Labels
/// sit at the start of their values in a single column (the default), or
/// above them in several; a horizontal list flows its items in wrapping
/// rows. Past [`max_items`](Self::max_items) a toggle shows the rest.
///
/// ```no_run
/// # use gpui_asterism::{MetadataList, MetadataListItem, ParentElement as _};
/// MetadataList::new("details")
///     .item(MetadataListItem::new("Status").child("Active"))
///     .item(MetadataListItem::new("Owner").child("Design systems"));
/// ```
#[derive(IntoElement)]
pub struct MetadataList {
    id: ElementId,
    columns: MetadataListColumns,
    label_position: Option<MetadataLabelPosition>,
    label_width: Option<Pixels>,
    max_items: Option<usize>,
    orientation: Axis,
    title: Option<AnyElement>,
    items: Vec<MetadataListItem>,
}

impl MetadataList {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            columns: MetadataListColumns::default(),
            label_position: None,
            label_width: None,
            max_items: None,
            orientation: Axis::Vertical,
            title: None,
            items: Vec::new(),
        }
    }

    #[must_use]
    pub fn columns(mut self, columns: MetadataListColumns) -> Self {
        self.columns = columns;
        self
    }

    /// Where labels go; by default at the start of their values in one
    /// column and above them in several.
    #[must_use]
    pub fn label_position(mut self, position: MetadataLabelPosition) -> Self {
        self.label_position = Some(position);
        self
    }

    /// The label column's width in a single column of side labels, in
    /// place of the widest label's.
    #[must_use]
    pub fn label_width(mut self, width: impl Into<Pixels>) -> Self {
        self.label_width = Some(width.into());
        self
    }

    /// How many items show before a toggle shows the rest.
    #[must_use]
    pub fn max_items(mut self, max: usize) -> Self {
        self.max_items = Some(max);
        self
    }

    /// Horizontal flows the items in wrapping rows, labels above values,
    /// ignoring columns, label settings and the item limit.
    #[must_use]
    pub fn orientation(mut self, orientation: Axis) -> Self {
        self.orientation = orientation;
        self
    }

    /// Content above the list, such as a heading.
    #[must_use]
    pub fn title(mut self, title: impl IntoElement) -> Self {
        self.title = Some(title.into_any_element());
        self
    }

    #[must_use]
    pub fn item(mut self, item: MetadataListItem) -> Self {
        self.items.push(item);
        self
    }

    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = MetadataListItem>) -> Self {
        self.items.extend(items);
        self
    }
}

/// The column count of a `repeat(auto-fill, minmax(280px, 1fr))` grid
/// `width` wide with `gap` between columns.
fn auto_fill_columns(width: f32, gap: f32) -> usize {
    // Truncation is the floor of a non-negative count.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fit = ((width + gap) / (MULTI_MIN_COLUMN + gap)).floor().max(1.0) as usize;
    fit
}

/// Text in the body type style, as Astryx's labels and values set it.
fn body(t: &Tokens) -> Div {
    div().type_style(&t.text.body)
}

/// The body font in `weight`, from the text style the list inherits.
fn body_style(t: &Tokens, weight: FontWeight, window: &Window) -> TextStyle {
    let mut style = window.text_style();
    style.font_size = px(t.text.body.size).into();
    style.font_weight = weight;
    style
}

/// A label's unrounded width, as Chrome sizes its `auto` label track (a
/// GPUI text element rounds its width up to a whole pixel).
fn label_text_width(label: &SharedString, style: &TextStyle, window: &Window) -> f32 {
    let size = px(match style.font_size {
        AbsoluteLength::Pixels(size) => f32::from(size),
        AbsoluteLength::Rems(rems) => rems.0 * f32::from(window.rem_size()),
    });
    f32::from(
        window
            .text_system()
            .shape_line(label.clone(), size, &[style.to_run(label.len())], None)
            .width,
    )
}

/// How far below its top Chrome puts a body line's baseline.
fn body_baseline(t: &Tokens, style: &TextStyle, window: &Window) -> f32 {
    let body = &t.text.body;
    ChromeLine::of(&style.font(), px(body.size), body.line_height(), window).baseline
}

/// How far a side label and its value move down so their first baselines
/// line up (Astryx's single column aligns them on their baselines): a
/// label centers its line, or its icon, in its least height, and an icon
/// box has its baseline at its bottom.
fn baseline_drops(line: f32, baseline: f32, icon_height: Option<f32>) -> (f32, f32) {
    let content = icon_height.map_or(line, |icon| icon.max(line));
    let height = content.max(SIDE_MIN_HEIGHT);
    let label = match icon_height {
        Some(icon) => (height + icon) / 2.0,
        None => (height - line) / 2.0 + baseline,
    };
    ((baseline - label).max(0.0), (label - baseline).max(0.0))
}

impl RenderOnce for MetadataList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base_tokens = cx.tokens();
        let columns_name = self.columns.astryx_name();
        let scoped = scoped_tokens(
            &base_tokens,
            Component::MetadataList,
            &[
                ("columns", columns_name.as_ref()),
                ("orientation", self.orientation.astryx_name()),
            ],
            cx,
        );
        let t = scoped.clone().unwrap_or(base_tokens);
        let id = self.id.clone();
        let named = |name: &'static str| ElementId::NamedChild(Arc::new(id.clone()), name.into());
        let horizontal = self.orientation == Axis::Horizontal;
        let position = if horizontal {
            MetadataLabelPosition::Top
        } else {
            self.label_position.unwrap_or(if self.columns.multiple() {
                MetadataLabelPosition::Top
            } else {
                MetadataLabelPosition::Start
            })
        };
        let show_all = window.use_keyed_state(named("all"), cx, |_, _| false);
        let showing_all = *show_all.read(cx);
        let max = (!horizontal).then_some(self.max_items).flatten();
        let exceeds = max.is_some_and(|max| self.items.len() > max);
        let mut items = self.items;
        if exceeds && !showing_all {
            items.truncate(max.unwrap_or_default());
        }
        let mut read = Vec::with_capacity(items.len());
        for item in &mut items {
            read.push(read_id(&item.label, None, window, cx));
            let value = std::mem::take(&mut item.value).into_iter();
            item.value = value.map(|value| read_content(value, window, cx)).collect();
        }
        let measures = window
            .use_keyed_state(named("measures"), cx, |_, _| Rc::new(Measures::default()))
            .read(cx)
            .clone();
        let width = *measures.width.borrow();
        let icons = measures.icons.replace(HashMap::new());

        let medium = FontWeight(t.font.weight.medium);
        let label_style = body_style(&t, medium, window);
        let label_widths: Vec<f32> = items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let icon = icons
                    .get(&i)
                    .map_or(0.0, |size| f32::from(size.width) + t.space.s2);
                icon + label_text_width(&item.label, &label_style, window)
            })
            .collect();
        let baseline = body_baseline(&t, &body_style(&t, FontWeight::NORMAL, window), window);
        let line = t.text.body.line_height();

        let label_color = t.color.text_secondary.hsla();
        let value_color = t.color.text_primary.hsla();
        let label_content = |index: usize, text: WrappedText, icon: Option<AnyElement>| {
            let has_icon = icon.is_some();
            let measures = measures.clone();
            div()
                .flex()
                .items_center()
                .gap(px(t.space.s2))
                .when(has_icon, |this| {
                    this.on_children_prepainted(move |bounds: Vec<Bounds<Pixels>>, _, _| {
                        if let Some(icon) = bounds.first() {
                            measures.icons.borrow_mut().insert(index, icon.size);
                        }
                    })
                })
                .when_some(icon, |this, icon| {
                    this.child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .text_color(label_color)
                            .child(icon),
                    )
                })
                .child(text.read_with(read[index].clone()))
        };
        let stacked = |index: usize, item: MetadataListItem| {
            div()
                .flex()
                .flex_col()
                .gap(px(t.space.s0_5))
                .min_w_0()
                .child(
                    body(&t)
                        .font_weight(medium)
                        .text_color(label_color)
                        .child(label_content(index, wrapped_text(item.label), item.icon)),
                )
                .child(body(&t).text_color(value_color).children(item.value))
        };
        let fitted = matches!(self.columns, MetadataListColumns::Count(n) if n > 1)
            || (self.columns != MetadataListColumns::Multi && self.label_width.is_none());
        let side_label = |index: usize, item_label: SharedString, icon: Option<AnyElement>| {
            // A column as wide as its widest label wraps none of them, also
            // where GPUI rounds its width down.
            let text = if fitted {
                exact_line(item_label)
            } else {
                wrapped_text(item_label)
            };
            body(&t)
                .font_weight(medium)
                .text_color(label_color)
                .min_h(px(SIDE_MIN_HEIGHT))
                .flex()
                .items_center()
                .child(label_content(index, text, icon))
        };
        let side_value = |value: Vec<AnyElement>| {
            body(&t)
                .text_color(value_color)
                .min_h(px(SIDE_MIN_HEIGHT))
                .children(value)
        };
        // Rows of `per_row` equal cells, `gap` apart both ways; a short last
        // row keeps the others' cell width.
        let equal_rows = |cells: Vec<Div>, per_row: usize, gap: f32| {
            let per_row = per_row.max(1);
            let mut rows = Vec::new();
            let mut cells = cells.into_iter().peekable();
            while cells.peek().is_some() {
                let row: Vec<Div> = cells.by_ref().take(per_row).collect();
                let fill = per_row - row.len();
                rows.push(
                    div()
                        .flex()
                        .gap(px(gap))
                        .children(row.into_iter().map(|cell| cell.flex_1().min_w_0()))
                        .children((0..fill).map(|_| div().flex_1())),
                );
            }
            div().flex().flex_col().gap(px(gap)).children(rows)
        };

        let list: Div = if horizontal {
            div().flex().flex_wrap().gap(px(t.space.s4)).children(
                items
                    .into_iter()
                    .enumerate()
                    .map(|(i, item)| stacked(i, item)),
            )
        } else if position == MetadataLabelPosition::Top {
            let cells = items
                .into_iter()
                .enumerate()
                .map(|(i, item)| stacked(i, item));
            match self.columns {
                MetadataListColumns::Single | MetadataListColumns::Count(0 | 1) => {
                    div().flex().flex_col().gap(px(t.space.s3)).children(cells)
                }
                MetadataListColumns::Count(n) => equal_rows(cells.collect(), n.into(), t.space.s4),
                MetadataListColumns::Multi => equal_rows(
                    cells.collect(),
                    auto_fill_columns(width, t.space.s4),
                    t.space.s4,
                ),
            }
        } else {
            match self.columns {
                MetadataListColumns::Multi => {
                    // Each label and each value takes its own cell.
                    let cells = items
                        .into_iter()
                        .enumerate()
                        .flat_map(|(i, item)| {
                            [side_label(i, item.label, item.icon), side_value(item.value)]
                        })
                        .collect();
                    equal_rows(cells, auto_fill_columns(width, t.space.s4), t.space.s4)
                }
                MetadataListColumns::Count(n) if n > 1 => {
                    // `repeat(n, auto minmax(0, 1fr))`: each label column as
                    // wide as its widest label, the values sharing the rest.
                    let per_row = usize::from(n);
                    let mut columns = vec![0.0_f32; per_row];
                    for (i, w) in label_widths.iter().enumerate() {
                        columns[i % per_row] = columns[i % per_row].max(*w);
                    }
                    let mut rows = Vec::new();
                    let mut items = items.into_iter().enumerate().peekable();
                    while items.peek().is_some() {
                        let row: Vec<(usize, MetadataListItem)> =
                            items.by_ref().take(per_row).collect();
                        let fill = per_row - row.len();
                        let start = row.len();
                        rows.push(
                            div()
                                .flex()
                                .gap(px(t.space.s4))
                                .children(row.into_iter().enumerate().flat_map(|(k, (i, item))| {
                                    [
                                        side_label(i, item.label, item.icon)
                                            .flex_none()
                                            .w(px(columns[k])),
                                        side_value(item.value).flex_1().min_w_0(),
                                    ]
                                }))
                                .children((start..start + fill).flat_map(|k| {
                                    [div().flex_none().w(px(columns[k])), div().flex_1()]
                                })),
                        );
                    }
                    div().flex().flex_col().gap(px(t.space.s4)).children(rows)
                }
                _ => {
                    let column = self
                        .label_width
                        .unwrap_or_else(|| px(label_widths.iter().copied().fold(0.0, f32::max)));
                    div().flex().flex_col().gap(px(t.space.s2)).children(
                        items.into_iter().enumerate().map(|(i, item)| {
                            let icon_height = item
                                .icon
                                .as_ref()
                                .map(|_| icons.get(&i).map_or(0.0, |s| f32::from(s.height)));
                            let (label_drop, value_drop) =
                                baseline_drops(line, baseline, icon_height);
                            div()
                                .flex()
                                .items_start()
                                .gap(px(t.space.s4))
                                .child(
                                    side_label(i, item.label, item.icon)
                                        .flex_none()
                                        .w(column)
                                        .mt(px(label_drop)),
                                )
                                .child(side_value(item.value).flex_1().min_w_0().mt(px(value_drop)))
                        }),
                    )
                }
            }
        };

        let toggle = exceeds.then(|| {
            let id = named("toggle");
            let focus = ControlFocus::new(&id, false, window, cx);
            let state = show_all.clone();
            let label = translate(
                cx,
                if showing_all {
                    "@astryx.metadataList.showLess"
                } else {
                    "@astryx.metadataList.showMore"
                },
                &[],
            );
            mirror::Button::new(id)
                .accessibility_label(label.clone())
                .track_focus(&focus.handle)
                .relative()
                .self_start()
                .py(px(t.space.s2))
                .type_style(&t.text.body)
                .font_weight(medium)
                .text_color(t.color.text_accent.hsla())
                .cursor(CursorStyle::PointingHand)
                .on_click(move |_, _, cx| {
                    state.update(cx, |all, cx| {
                        *all = !*all;
                        cx.notify();
                    });
                })
                .child(label)
                .children(focus.ring(&t, t.focus.outline_color, 0.0, 0.0))
        });

        let has_title = self.title.is_some();
        let root = div()
            .flex()
            .flex_col()
            // A list width or an icon size that moved since the last frame
            // lays the list out again.
            .on_children_prepainted(move |bounds: Vec<Bounds<Pixels>>, window, _| {
                let list_width = bounds
                    .get(usize::from(has_title))
                    .map(|b| f32::from(b.size.width))
                    .unwrap_or_default();
                let width_moved = (list_width - *measures.width.borrow()).abs() > 0.01;
                if width_moved {
                    *measures.width.borrow_mut() = list_width;
                }
                if width_moved || *measures.icons.borrow() != icons {
                    // `refresh` is ignored while the window draws.
                    window.request_animation_frame();
                }
            })
            .when_some(self.title, |this, title| {
                this.child(
                    div()
                        .mb(px(t.space.s3))
                        .child(read_content(title, window, cx)),
                )
            })
            .child(list)
            .children(toggle);
        scope(scoped, root)
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder() {
        let list = MetadataList::new("details")
            .columns(MetadataListColumns::Count(2))
            .label_position(MetadataLabelPosition::Start)
            .max_items(3)
            .item(MetadataListItem::new("Status").child("Active"))
            .items([MetadataListItem::new("Owner").child("Design")]);
        assert_eq!(list.columns, MetadataListColumns::Count(2));
        assert_eq!(list.max_items, Some(3));
        assert_eq!(list.items.len(), 2);
        assert_eq!(list.items[0].value.len(), 1);
        assert_eq!(MetadataListColumns::Count(3).astryx_name(), "3");
    }

    #[test]
    fn labels_and_values_meet_on_their_baselines() {
        // A 20px line centered in the 24px least height: the value drops 2.
        assert_eq!(baseline_drops(20.0, 15.0, None), (0.0, 2.0));
        // A 16px icon, its box's bottom the label's baseline (20).
        assert_eq!(baseline_drops(20.0, 15.0, Some(16.0)), (0.0, 5.0));
        // A 24px line fills the least height.
        assert_eq!(baseline_drops(24.0, 16.0, None), (0.0, 0.0));
    }

    #[test]
    fn auto_fill_fits_columns_of_at_least_280() {
        assert_eq!(auto_fill_columns(0.0, 16.0), 1);
        assert_eq!(auto_fill_columns(575.0, 16.0), 1);
        assert_eq!(auto_fill_columns(576.0, 16.0), 2);
        assert_eq!(auto_fill_columns(900.0, 16.0), 3);
    }
}
