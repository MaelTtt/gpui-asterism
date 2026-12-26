//! Astryx's Pagination: previous and next buttons around page numbers, a
//! count, dots or a page box, with an optional page-size selector.

use std::{rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, Axis, ElementId, Empty, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Refineable as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{self, div};
use gpui::accesskit::AriaCurrent;

use super::{
    Button, ButtonVariant, ElementSize, EntryErrorBehavior, FieldStatusVariant, NumberInput,
    Selector, Text, TextColor, TextSize,
    copied::announcement,
    focus::ControlFocus,
    icon::{Glyph, current_color_icon},
    radio_keys::horizontal_radio_keys,
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    aria::ReadAs,
    components::astryx_values,
    i18n::{MessageArg, translate},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// What a [`Pagination`] shows between its previous and next buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PaginationVariant {
    /// Page number buttons, with an ellipsis for the pages left out.
    #[default]
    Pages,
    /// "11–20 of 95". Needs [`total_items`](Pagination::total_items).
    Count,
    /// "Page 3 of 12". Needs a known page count.
    Compact,
    /// A dot per page, as a radio group. Needs a known page count.
    Dots,
    /// "Page \[ 3 \] / 12", with an editable page box.
    Input,
    /// Only the previous and next buttons.
    None,
}

astryx_values!(PaginationVariant { Pages => "pages", Count => "count", Compact => "compact", Dots => "dots", Input => "input", None => "none" });

/// The size of a [`Pagination`]'s controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PaginationSize {
    Sm,
    #[default]
    Md,
}

astryx_values!(PaginationSize { Sm => "sm", Md => "md" });

impl PaginationSize {
    fn element(self) -> ElementSize {
        match self {
            Self::Sm => ElementSize::Sm,
            Self::Md => ElementSize::Md,
        }
    }
}

/// One slot of [`page_range`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageRangeItem {
    Page(usize),
    /// Pages left out.
    Ellipsis,
}

/// The pages the `pages` variant shows around `current` out of `total`,
/// with `siblings` pages on each side of it, as Astryx's
/// `generatePageRange`: the first and last pages always, and an ellipsis
/// for each run left out. The number of slots stays `5 + 2 * siblings`
/// wherever `current` is, so the row does not change length.
///
/// ```
/// # use gpui_asterism::{page_range, PageRangeItem::{Page, Ellipsis}};
/// assert_eq!(
///     page_range(5, 10, 1),
///     [Page(1), Ellipsis, Page(4), Page(5), Page(6), Ellipsis, Page(10)],
/// );
/// ```
#[must_use]
pub fn page_range(current: usize, total: usize, siblings: usize) -> Vec<PageRangeItem> {
    use PageRangeItem::{Ellipsis, Page};
    let slots = 5 + 2 * siblings;
    if total <= slots {
        return (1..=total).map(Page).collect();
    }
    let left = current.saturating_sub(siblings).max(1);
    let right = (current + siblings).min(total);
    let left_ellipsis = left > 2;
    let right_ellipsis = right < total - 1;
    let edge = 3 + 2 * siblings;
    let mut pages = Vec::with_capacity(slots);
    match (left_ellipsis, right_ellipsis) {
        (false, true) => {
            pages.extend((1..=edge).map(Page));
            pages.extend([Ellipsis, Page(total)]);
        }
        (true, false) => {
            pages.extend([Page(1), Ellipsis]);
            pages.extend((total - edge + 1..=total).map(Page));
        }
        _ => {
            pages.extend([Page(1), Ellipsis]);
            pages.extend((left..=right).map(Page));
            pages.extend([Ellipsis, Page(total)]);
        }
    }
    pages
}

type PageHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// Astryx's pagination: controls to move through pages of content.
///
/// Give it the data's shape: [`total_items`](Self::total_items) (with
/// [`page_size`](Self::page_size)), [`total_pages`](Self::total_pages), or
/// for a cursor with no known total, [`has_more`](Self::has_more). It draws
/// nothing when there are no items or no pages. Controlled: `on_change`
/// reports the page asked for, and the caller passes it back as `page`.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Pagination::new("results", 3)
///     .total_items(200)
///     .page_size(20)
///     .on_change(|page, _, _| println!("page {page}"));
/// ```
#[derive(IntoElement)]
pub struct Pagination {
    id: ElementId,
    page: usize,
    on_change: Option<PageHandler>,
    total_items: Option<usize>,
    total_pages: Option<usize>,
    has_more: bool,
    page_size: Option<usize>,
    page_size_options: Vec<usize>,
    on_page_size_change: Option<PageHandler>,
    variant: PaginationVariant,
    page_label: Option<SharedString>,
    has_first_last: Option<bool>,
    step: usize,
    sibling_count: usize,
    size: PaginationSize,
    disabled: bool,
    label: Option<SharedString>,
    style: StyleRefinement,
}

impl Pagination {
    /// Controls on `page`, counted from 1.
    pub fn new(id: impl Into<ElementId>, page: usize) -> Self {
        Self {
            id: id.into(),
            page,
            on_change: None,
            total_items: None,
            total_pages: None,
            has_more: false,
            page_size: None,
            page_size_options: Vec::new(),
            on_page_size_change: None,
            variant: PaginationVariant::default(),
            page_label: None,
            has_first_last: None,
            step: 1,
            sibling_count: 1,
            size: PaginationSize::default(),
            disabled: false,
            label: None,
            style: StyleRefinement::default(),
        }
    }

    /// Called with the page asked for, by reference so `cx.listener` fits.
    #[must_use]
    pub fn on_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// The number of items; the page count is it over the page size, unless
    /// [`total_pages`](Self::total_pages) gives it.
    #[must_use]
    pub fn total_items(mut self, total: usize) -> Self {
        self.total_items = Some(total);
        self
    }

    /// The number of pages, for data whose item count is unknown or whose
    /// pages are capped.
    #[must_use]
    pub fn total_pages(mut self, total: usize) -> Self {
        self.total_pages = Some(total);
        self
    }

    /// Whether a page follows this one, for cursor pagination with no known
    /// total.
    #[must_use]
    pub fn has_more(mut self, has_more: bool) -> Self {
        self.has_more = has_more;
        self
    }

    /// Items per page; 10 by default, and at least 1.
    #[must_use]
    pub fn page_size(mut self, size: usize) -> Self {
        self.page_size = Some(size);
        self
    }

    /// The page sizes to choose from, in a selector before the controls.
    #[must_use]
    pub fn page_size_options(mut self, options: impl IntoIterator<Item = usize>) -> Self {
        self.page_size_options = options.into_iter().collect();
        self
    }

    /// Called with the page size chosen. The page then goes back to 1,
    /// through [`on_change`](Self::on_change).
    #[must_use]
    pub fn on_page_size_change(
        mut self,
        handler: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_page_size_change = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: PaginationVariant) -> Self {
        self.variant = variant;
        self
    }

    /// The noun before the `input` variant's page box, such as "Row";
    /// Astryx's localized "Page" by default.
    #[must_use]
    pub fn page_label(mut self, label: impl Into<SharedString>) -> Self {
        self.page_label = Some(label.into());
        self
    }

    /// First and last page buttons around previous and next: shown by
    /// default in the `input` variant, only when asked for in `compact`, and
    /// never in the others or with no known page count.
    #[must_use]
    pub fn has_first_last(mut self, has_first_last: bool) -> Self {
        self.has_first_last = Some(has_first_last);
        self
    }

    /// Pages previous and next move by, stopping at the first and last
    /// page; at least 1. Their accessible names then say so.
    #[must_use]
    pub fn step(mut self, step: usize) -> Self {
        self.step = step;
        self
    }

    /// Page buttons on each side of the current one, in the `pages` variant.
    #[must_use]
    pub fn sibling_count(mut self, count: usize) -> Self {
        self.sibling_count = count;
        self
    }

    #[must_use]
    pub fn size(mut self, size: PaginationSize) -> Self {
        self.size = size;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The navigation landmark's name; Astryx's localized "Pagination" by
    /// default.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl Styled for Pagination {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// `pagination-input` box widths: the field's height, wider by
/// `--spacing-10` while a rejected entry shows its status icon.
fn page_box_width(size: ElementSize, rejected: bool, t: &asterism_tokens::Tokens) -> f32 {
    size.element(t) + if rejected { t.space.s10 } else { 0.0 }
}

impl RenderOnce for Pagination {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let page_size = self.page_size.unwrap_or(10).max(1);
        let total = self
            .total_pages
            .or_else(|| self.total_items.map(|items| items.div_ceil(page_size)));
        if self.total_items == Some(0) || total == Some(0) {
            return Empty.into_any_element();
        }
        let named = {
            let id = Arc::new(self.id.clone());
            move |name: SharedString| ElementId::NamedChild(id.clone(), name)
        };
        let rejected = window.use_keyed_state(named("rejected".into()), cx, |_, _| false);
        let said = window.use_keyed_state(named("said".into()), cx, |_, _| None::<SharedString>);
        let change_said = said.clone();
        let dot_focuses: Vec<ControlFocus> = match (self.variant, total) {
            (PaginationVariant::Dots, Some(total)) => (1..=total)
                .map(|n| {
                    ControlFocus::new(&named(format!("dot-{n}").into()), self.disabled, window, cx)
                })
                .collect(),
            _ => Vec::new(),
        };
        let t = cx.tokens();
        let c = &t.color;
        let icons = &cx.theme().astryx().icons;
        let tr = |key: &str, args: &[(&str, MessageArg)]| translate(cx, key, args);

        let page = self.page;
        let disabled = self.disabled;
        let step = self.step.max(1);
        let has_previous = page > 1;
        let has_next = total.map_or(self.has_more, |total| page < total);
        let size = self.size.element();
        let is_sm = self.size == PaginationSize::Sm;
        let rem = f32::from(window.rem_size());
        let icon_size = rem * if is_sm { 1.0 } else { 1.25 };
        let on_change = self.on_change.clone();
        let change: Rc<dyn Fn(usize, &mut Window, &mut App)> = Rc::new(move |page, window, cx| {
            if disabled {
                return;
            }
            let current = ("current", page.into());
            let text = match total {
                Some(total) => translate(
                    cx,
                    "@astryx.pagination.pageOfTotal",
                    &[current, ("total", total.into())],
                ),
                None => translate(cx, "@astryx.pagination.pageAnnounce", &[current]),
            };
            change_said.update(cx, |said, _| *said = Some(text));
            if let Some(on_change) = &on_change {
                on_change(&page, window, cx);
            }
            window.refresh();
        });

        let has_first_last = match self.variant {
            PaginationVariant::Input => self.has_first_last.unwrap_or(true),
            PaginationVariant::Compact => self.has_first_last == Some(true),
            _ => false,
        };
        let first_last = if has_first_last { total } else { None };
        let compact = self.variant == PaginationVariant::Compact;

        let nav = |name: &'static str, label: SharedString, glyph: Glyph, target, available| {
            let enabled = available && !disabled;
            let change = change.clone();
            Button::new(named(name.into()), label.clone())
                .variant(ButtonVariant::Ghost)
                .size(size)
                .icon(current_color_icon(
                    glyph.directional().of(icons),
                    icon_size,
                    0.0,
                ))
                .icon_only(true)
                .disabled(!enabled)
                .when(enabled, |this| this.tooltip(label))
                .on_click(move |_, window, cx| change(target, window, cx))
        };
        let previous_label = if step > 1 {
            tr("@astryx.pagination.previousBy", &[("step", step.into())])
        } else {
            tr("@astryx.pagination.previous", &[])
        };
        let next_label = if step > 1 {
            tr("@astryx.pagination.nextBy", &[("step", step.into())])
        } else {
            tr("@astryx.pagination.next", &[])
        };
        let last = total.unwrap_or(usize::MAX);
        let previous_target = page.saturating_sub(step).max(1).min(last);
        let next_target = (page + step).min(last);

        // `pagination-ellipsis`, `pagination-input-label` and
        // `pagination-input-total`: secondary text in the label type, or
        // supporting for `sm`, in the page's weight.
        let small_type = if is_sm {
            t.text.supporting
        } else {
            t.text.label
        };
        let secondary = |text: SharedString| {
            div()
                .flex_none()
                .whitespace_nowrap()
                .type_style(&small_type)
                .font_weight(FontWeight(t.font.weight.normal))
                .text_color(c.text_secondary.hsla())
                .child(wrapped_text(text))
        };
        let info = |text: SharedString| {
            div()
                .flex()
                .items_center()
                .whitespace_nowrap()
                .child(
                    Text::new(text)
                        .size(TextSize::Sm)
                        .color(TextColor::Secondary),
                )
                .into_any_element()
        };

        let indicator: Option<AnyElement> = match self.variant {
            PaginationVariant::Pages => total.map(|total| {
                let ellipsis_box = px(size.element(&t));
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(t.space.s1))
                    .children(
                        page_range(page, total, self.sibling_count)
                            .into_iter()
                            .enumerate()
                            .map(|(i, item)| match item {
                                PageRangeItem::Ellipsis => secondary("…".into())
                                    .id(named(format!("ellipsis-{i}").into()))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .min_w(ellipsis_box)
                                    .min_h(ellipsis_box)
                                    .into_any_element(),
                                PageRangeItem::Page(n) => {
                                    let change = change.clone();
                                    Button::new(
                                        named(format!("page-{n}").into()),
                                        tr("@astryx.pagination.goToPage", &[("page", n.into())]),
                                    )
                                    .shown_label(n.to_string())
                                    .variant(ButtonVariant::Ghost)
                                    .size(size)
                                    .disabled(disabled)
                                    .when(n == page, |this| {
                                        this.fill(c.neutral).current(AriaCurrent::Page)
                                    })
                                    .on_click(move |_, window, cx| change(n, window, cx))
                                    .into_any_element()
                                }
                            }),
                    )
                    .into_any_element()
            }),
            PaginationVariant::Count => self.total_items.map(|items| {
                let from = (page - 1).saturating_mul(page_size) + 1;
                let to = page.saturating_mul(page_size).min(items);
                info(tr(
                    "@astryx.pagination.count",
                    &[
                        ("from", from.into()),
                        ("to", to.into()),
                        ("total", items.into()),
                    ],
                ))
            }),
            PaginationVariant::Compact => total.map(|total| {
                info(tr(
                    "@astryx.pagination.pageOfTotal",
                    &[("current", page.into()), ("total", total.into())],
                ))
            }),
            PaginationVariant::Dots => total.map(|total| {
                let dot = px(if is_sm { t.space.s1_5 } else { t.space.s2 });
                let keys = {
                    let handles = dot_focuses.iter().map(|focus| Some(focus.handle.clone()));
                    let change = change.clone();
                    horizontal_radio_keys(
                        handles.collect(),
                        page.checked_sub(1),
                        move |index, window, cx| change(index + 1, window, cx),
                    )
                };
                let radios = (1..=total).zip(dot_focuses).map(|(n, focus)| {
                    let id = named(format!("dot-{n}").into());
                    let active = n == page;
                    let change = change.clone();
                    mirror::Radio::new(id)
                        .checked(active)
                        .disabled(disabled)
                        .track_focus(&focus.handle)
                        .set_position(n, total)
                        .accessibility_label(tr(
                            "@astryx.pagination.pageAnnounce",
                            &[("current", n.into())],
                        ))
                        .relative()
                        .flex_none()
                        .size(dot)
                        .rounded_full()
                        .bg(if active { c.accent } else { c.neutral }.hsla())
                        .when(disabled, |this| this.opacity(0.5))
                        .when(!disabled, |this| this.cursor_pointer())
                        .on_change(move |_, _, window, cx| change(n, window, cx))
                        .children(focus.ring(&t, t.focus.outline_color, f32::from(dot) / 2.0, 0.0))
                });
                mirror::RadioGroup::new(named("dots".into()))
                    .axis(Axis::Horizontal)
                    .aria_label(tr("@astryx.pagination.pageIndicators", &[]))
                    .capture_key_down(keys)
                    .flex()
                    .items_center()
                    .gap(px(t.space.s1))
                    .children(radios)
                    .into_any_element()
            }),
            PaginationVariant::Input => {
                let is_rejected = *rejected.read(cx);
                let page_label = self
                    .page_label
                    .clone()
                    .unwrap_or_else(|| tr("@astryx.pagination.pageLabel", &[]));
                let change = change.clone();
                let field = NumberInput::new(
                    named("input".into()),
                    tr("@astryx.pagination.goToPageInput", &[]),
                )
                .label_hidden(true)
                .entry_error_behavior(EntryErrorBehavior::Complete)
                .value(page as f64)
                .min(1.0)
                .max(total.map(|total| total as f64))
                .integer_only(true)
                .size(size)
                .status_variant(FieldStatusVariant::Tooltip)
                .width(px(page_box_width(size, is_rejected, &t)))
                .disabled(disabled || total.is_none())
                .on_entry_error_change(move |error, window, cx| {
                    rejected.update(cx, |rejected, _| *rejected = error.is_some());
                    window.refresh();
                })
                .on_change(move |value, window, cx| {
                    if let Some(value) = *value {
                        let next = value as usize;
                        if next != page {
                            change(next, window, cx);
                        }
                    }
                });
                Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(t.space.s1))
                        .whitespace_nowrap()
                        .child(secondary(page_label))
                        .child(field)
                        .when_some(total, |this, total| {
                            let total = tr(
                                "@astryx.pagination.ofTotalPages",
                                &[("total", total.into())],
                            );
                            let shown = secondary(total.clone());
                            this.child(ReadAs(shown, total))
                        })
                        .into_any_element(),
                )
            }
            PaginationVariant::None => None,
        };

        let page_sizes = (!self.page_size_options.is_empty()).then(|| {
            let on_page_size_change = self.on_page_size_change.clone();
            let change = change.clone();
            div().flex().items_center().gap(px(t.space.s2)).child(
                Selector::new(
                    named("page-size".into()),
                    tr("@astryx.pagination.itemsPerPage", &[]),
                )
                .label_hidden(true)
                .options(
                    self.page_size_options
                        .iter()
                        .map(|option| SharedString::from(option.to_string())),
                )
                .value(page_size.to_string())
                .size(size)
                .disabled(disabled)
                // Astryx's `PAGE_SIZE_SELECTOR_WIDTH`.
                .width(px(80.0))
                .on_change(move |value, window, cx| {
                    if let (Some(handler), Ok(size)) =
                        (&on_page_size_change, value.parse::<usize>())
                    {
                        handler(&size, window, cx);
                    }
                    change(1, window, cx);
                }),
            )
        });

        let s1 = px(t.space.s1);
        let controls = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(s1)
            .min_w_0()
            .when_some(first_last, |this, _| {
                this.child(
                    nav(
                        "first",
                        tr("@astryx.pagination.first", &[]),
                        Glyph::ChevronsLeft,
                        1,
                        has_previous,
                    )
                    .when(compact, |this| this.mr(-s1)),
                )
            })
            .child(nav(
                "previous",
                previous_label,
                Glyph::ChevronLeft,
                previous_target,
                has_previous,
            ))
            .children(indicator)
            .child(nav(
                "next",
                next_label,
                Glyph::ChevronRight,
                next_target,
                has_next,
            ))
            .when_some(first_last, |this, total| {
                this.child(
                    nav(
                        "last",
                        tr("@astryx.pagination.last", &[]),
                        Glyph::ChevronsRight,
                        total,
                        has_next,
                    )
                    .when(compact, |this| this.ml(-s1)),
                )
            });

        let label = self
            .label
            .clone()
            .unwrap_or_else(|| tr("@astryx.pagination.label", &[]));
        let style = self.style;
        let said = said.read(cx).clone();
        div()
            .id(self.id)
            .role(Role::Navigation)
            .aria_label(label)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(t.space.s4))
            .font_stack(cx.theme().body_font())
            .children(page_sizes)
            .child(controls)
            .children(said.map(|text| announcement("page".into(), text)))
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{PageRangeItem::Ellipsis, PageRangeItem::Page, *};

    #[test]
    fn page_range_matches_astryx() {
        assert_eq!(page_range(1, 5, 1), (1..=5).map(Page).collect::<Vec<_>>());
        assert_eq!(page_range(1, 7, 1), (1..=7).map(Page).collect::<Vec<_>>());
        assert_eq!(
            page_range(1, 10, 1),
            [
                Page(1),
                Page(2),
                Page(3),
                Page(4),
                Page(5),
                Ellipsis,
                Page(10)
            ]
        );
        assert_eq!(
            page_range(10, 10, 1),
            [
                Page(1),
                Ellipsis,
                Page(6),
                Page(7),
                Page(8),
                Page(9),
                Page(10)
            ]
        );
        assert_eq!(
            page_range(5, 10, 1),
            [
                Page(1),
                Ellipsis,
                Page(4),
                Page(5),
                Page(6),
                Ellipsis,
                Page(10)
            ]
        );
        // Page 3's left sibling is page 2, so no ellipsis on the left.
        assert_eq!(
            page_range(3, 10, 1),
            [
                Page(1),
                Page(2),
                Page(3),
                Page(4),
                Page(5),
                Ellipsis,
                Page(10)
            ]
        );
        // From page 4, as in Astryx, an ellipsis stands for page 2 alone.
        assert_eq!(
            page_range(4, 10, 1),
            [
                Page(1),
                Ellipsis,
                Page(3),
                Page(4),
                Page(5),
                Ellipsis,
                Page(10)
            ]
        );
        assert_eq!(
            page_range(10, 20, 2),
            [
                Page(1),
                Ellipsis,
                Page(8),
                Page(9),
                Page(10),
                Page(11),
                Page(12),
                Ellipsis,
                Page(20)
            ]
        );
        assert_eq!(
            page_range(3, 20, 0),
            [Page(1), Ellipsis, Page(3), Ellipsis, Page(20)]
        );
        assert!(page_range(1, 0, 1).is_empty());
    }

    #[test]
    fn builder_sets_every_option() {
        let p = Pagination::new("p", 3)
            .total_items(95)
            .page_size(0)
            .page_size_options([10, 25])
            .variant(PaginationVariant::Input)
            .page_label("Row")
            .has_first_last(false)
            .step(0)
            .sibling_count(2)
            .size(PaginationSize::Sm)
            .disabled(true)
            .label("Results")
            .on_change(|_, _, _| {})
            .on_page_size_change(|_, _, _| {});
        assert_eq!(p.page, 3);
        assert_eq!(p.total_items, Some(95));
        assert_eq!(p.page_size, Some(0));
        assert_eq!(p.page_size_options, [10, 25]);
        assert_eq!(p.variant, PaginationVariant::Input);
        assert_eq!(p.has_first_last, Some(false));
        assert_eq!(p.sibling_count, 2);
        assert_eq!(p.size, PaginationSize::Sm);
        assert!(p.disabled && p.on_change.is_some() && p.on_page_size_change.is_some());
    }
}
