//! Astryx's `TransferListSelector`: a field whose popup holds a
//! [`TransferList`].

use std::{rc::Rc, sync::Arc};

use gpui::{
    App, ElementId, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    prelude::FluentBuilder as _, px,
};

use super::{
    Button, ButtonVariant, ComplexSelector, ElementSize, FieldStatusVariant, InputStatus,
    PopoverPlacement, ReorderMove, Reorderable, TransferList, TransferListOption, astryx_values,
    scroll_chain::{ContainScroll as _, scroll_handle},
    selector_field::OpenChangeHandler,
};
use crate::{
    aria::Aria as _,
    fade,
    i18n::translate,
    mirror::div,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The width of the field and its popup in rems, where the window has room
/// (`DEFAULT_SELECTOR_WIDTH`).
const DEFAULT_WIDTH: f32 = 41.0;

type ChangeHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;

/// When a [`TransferListSelector`] reports a change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TransferListCommitBehavior {
    /// As each option moves.
    #[default]
    Immediate,
    /// All at once, when the person applies them.
    Staged,
}

astryx_values!(TransferListCommitBehavior {
    Immediate => "immediate",
    Staged => "staged",
});

/// The changes not applied yet, and what they started from.
#[derive(Default)]
struct Draft {
    values: Option<Vec<SharedString>>,
    applied: Vec<SharedString>,
    behavior: TransferListCommitBehavior,
}

/// A field whose popup holds a [`TransferList`], for choosing options from
/// many where there is no room for the lists themselves.
///
/// Controlled: `on_change` reports the values selected next, in order. They
/// are reported as each option moves, or with
/// [`commit_behavior`](Self::commit_behavior) once the person applies them.
///
/// ```no_run
/// # use gpui_asterism::*;
/// # struct Columns { shown: Vec<SharedString> }
/// # impl Render for Columns {
/// # fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
/// TransferListSelector::new("columns", "Table columns")
///     .options([
///         TransferListOption::new("name", "Name"),
///         TransferListOption::new("status", "Status"),
///     ])
///     .value(self.shown.clone())
///     .commit_behavior(TransferListCommitBehavior::Staged)
///     .on_change(cx.listener(|this, shown: &[SharedString], _, cx| {
///         this.shown = shown.to_vec();
///         cx.notify();
///     }))
/// # }
/// # }
/// ```
#[derive(IntoElement)]
pub struct TransferListSelector {
    id: ElementId,
    selector: ComplexSelector,
    list: TransferList,
    value: Vec<SharedString>,
    on_change: Option<ChangeHandler>,
    commit_behavior: TransferListCommitBehavior,
    trigger_label: Option<SharedString>,
    apply_label: Option<SharedString>,
    cancel_label: Option<SharedString>,
    reorderable: Option<Reorderable>,
    disabled: bool,
    loading: bool,
    width: Option<Pixels>,
    on_open_change: Option<OpenChangeHandler>,
}

impl TransferListSelector {
    /// A selector; `label` is shown above it, and names it and its lists.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        let (id, label) = (id.into(), label.into());
        let list = ElementId::NamedChild(Arc::new(id.clone()), "list".into());
        Self {
            selector: ComplexSelector::new(id.clone(), label.clone()),
            list: TransferList::new(list, label).label_hidden(true),
            id,
            value: Vec::new(),
            on_change: None,
            commit_behavior: TransferListCommitBehavior::default(),
            trigger_label: None,
            apply_label: None,
            cancel_label: None,
            reorderable: None,
            disabled: false,
            loading: false,
            width: None,
            on_open_change: None,
        }
    }

    /// All the options, those selected included.
    #[must_use]
    pub fn options(mut self, options: impl IntoIterator<Item = TransferListOption>) -> Self {
        self.list = self.list.options(options);
        self
    }

    /// The values selected, in the order they show.
    #[must_use]
    pub fn value(mut self, value: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.value = value.into_iter().map(Into::into).collect();
        self
    }

    /// Called with the values to select next.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// When changes are reported: as each option moves, or once the person
    /// applies them with a button under the lists. Another button, and
    /// closing the popup, drop them.
    #[must_use]
    pub fn commit_behavior(mut self, behavior: TransferListCommitBehavior) -> Self {
        self.commit_behavior = behavior;
        self
    }

    /// The label of the button that applies staged changes, "Apply" by
    /// default.
    #[must_use]
    pub fn apply_label(mut self, label: impl Into<SharedString>) -> Self {
        self.apply_label = Some(label.into());
        self
    }

    /// The label of the button that drops staged changes, "Cancel" by
    /// default.
    #[must_use]
    pub fn cancel_label(mut self, label: impl Into<SharedString>) -> Self {
        self.cancel_label = Some(label.into());
        self
    }

    /// What the field shows, how many values are selected by default.
    #[must_use]
    pub fn trigger_label(mut self, label: impl Into<SharedString>) -> Self {
        self.trigger_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.selector = self.selector.label_hidden(hidden);
        self
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.selector = self.selector.description(description);
        self
    }

    /// Help for an [`InfoTip`](crate::InfoTip) after the label, named
    /// "About {label}" (`labelTooltip`).
    #[must_use]
    pub fn label_tooltip(mut self, help: impl Into<SharedString>) -> Self {
        self.selector = self.selector.label_tooltip(help);
        self
    }

    #[must_use]
    pub fn optional(mut self, optional: bool) -> Self {
        self.selector = self.selector.optional(optional);
        self
    }

    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.selector = self.selector.required(required);
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows a spinner in the field, and takes no change until it ends.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.selector = self.selector.size(size);
        self
    }

    #[must_use]
    pub fn status(mut self, status: InputStatus) -> Self {
        self.selector = self.selector.status(status);
        self
    }

    #[must_use]
    pub fn status_variant(mut self, variant: FieldStatusVariant) -> Self {
        self.selector = self.selector.status_variant(variant);
        self
    }

    /// The width of the field and of its popup. Below 40 rem the lists stand
    /// one over the other.
    #[must_use]
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = Some(width.into());
        self
    }

    #[must_use]
    pub fn placement(mut self, placement: PopoverPlacement) -> Self {
        self.selector = self.selector.placement(placement);
        self
    }

    /// Controls whether the popup is open; report requests with
    /// [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.selector = self.selector.open(open);
        self
    }

    /// Start with the popup open on first mount (uncontrolled).
    #[must_use]
    pub fn default_open(mut self, default_open: bool) -> Self {
        self.selector = self.selector.default_open(default_open);
        self
    }

    /// Called as the popup opens and closes, by reference so `cx.listener`
    /// fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// The heading of the selected options, "Selected" by default.
    #[must_use]
    pub fn selected_label(mut self, label: impl Into<SharedString>) -> Self {
        self.list = self.list.selected_label(label);
        self
    }

    /// The heading of the available options, "Available" by default.
    #[must_use]
    pub fn available_label(mut self, label: impl Into<SharedString>) -> Self {
        self.list = self.list.available_label(label);
        self
    }

    /// Shows a field that searches both lists.
    #[must_use]
    pub fn has_search(mut self, has_search: bool) -> Self {
        self.list = self.list.has_search(has_search);
        self
    }

    /// The search field's accessible name, "Search {label}" by default.
    #[must_use]
    pub fn search_label(mut self, label: impl Into<SharedString>) -> Self {
        self.list = self.list.search_label(label);
        self
    }

    #[must_use]
    pub fn search_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.list = self.list.search_placeholder(placeholder);
        self
    }

    /// Lets a person put the selected options in order, each by a handle on
    /// its row. A move is reported to `reorderable` as it is made. While
    /// changes are staged it is one of them, and reported with the others to
    /// [`on_change`](Self::on_change).
    #[must_use]
    pub fn reorderable(mut self, reorderable: Reorderable) -> Self {
        self.reorderable = Some(reorderable);
        self
    }

    /// Shows a button that selects every option that can move.
    #[must_use]
    pub fn has_select_all(mut self, has_select_all: bool) -> Self {
        self.list = self.list.has_select_all(has_select_all);
        self
    }

    /// Shows a button that removes every selected option that can move.
    #[must_use]
    pub fn has_clear(mut self, has_clear: bool) -> Self {
        self.list = self.list.has_clear(has_clear);
        self
    }

    /// Draws an option's row, beside its button, in place of its label.
    #[must_use]
    pub fn render_option<E: IntoElement>(
        mut self,
        render: impl Fn(&TransferListOption, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.list = self.list.render_option(render);
        self
    }

    /// Shown while no option is selected.
    #[must_use]
    pub fn selected_empty_text(mut self, text: impl Into<SharedString>) -> Self {
        self.list = self.list.selected_empty_text(text);
        self
    }

    /// Shown once every option is selected.
    #[must_use]
    pub fn available_empty_text(mut self, text: impl Into<SharedString>) -> Self {
        self.list = self.list.available_empty_text(text);
        self
    }

    /// Shown in a list the search finds nothing in.
    #[must_use]
    pub fn empty_search_text(mut self, text: impl Into<SharedString>) -> Self {
        self.list = self.list.empty_search_text(text);
        self
    }
}

impl RenderOnce for TransferListSelector {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let named =
            |name: &'static str| ElementId::NamedChild(Arc::new(self.id.clone()), name.into());
        let draft = window.use_keyed_state(named("draft"), cx, |_, _| Draft::default());
        let applied = self.value;
        let behavior = self.commit_behavior;
        let staged = behavior == TransferListCommitBehavior::Staged;
        let values = draft.update(cx, |draft, _| {
            if draft.applied != applied || draft.behavior != behavior {
                *draft = Draft {
                    values: None,
                    applied: applied.clone(),
                    behavior,
                };
            }
            draft.values.clone()
        });
        let shown = values.unwrap_or_else(|| applied.clone());
        let changed = shown != applied;

        let on_change = self.on_change;
        let on_apply = on_change.clone();
        let commit = {
            let draft = draft.clone();
            move |next: &[SharedString], window: &mut Window, cx: &mut App| {
                if staged {
                    keep(&draft, next.to_vec(), cx);
                } else if let Some(on_change) = &on_change {
                    on_change(next, window, cx);
                }
            }
        };
        let apply = self
            .apply_label
            .unwrap_or_else(|| translate(cx, "@astryx.transferListSelector.apply", &[]));
        let cancel = self
            .cancel_label
            .unwrap_or_else(|| translate(cx, "@astryx.transferListSelector.cancel", &[]));
        let trigger = self.trigger_label.unwrap_or_else(|| {
            translate(
                cx,
                "@astryx.transferListSelector.triggerLabel",
                &[("count", applied.len().into())],
            )
        });
        let reorderable = self.reorderable.map(|owner| {
            if !staged {
                return owner;
            }
            let (draft, shown) = (draft.clone(), shown.clone());
            let checks = owner;
            Reorderable::new(move |step: &ReorderMove, _, cx| {
                let mut next = shown.clone();
                if let Some(from) = next.iter().position(|value| *value == step.key) {
                    let value = next.remove(from);
                    next.insert(step.to.min(next.len()), value);
                    keep(&draft, next, cx);
                }
            })
            .is_reorderable(move |key| checks.can_move(key))
        });

        let busy = self.loading;
        let list = self
            .list
            .value(shown.clone())
            .disabled(self.disabled)
            .busy(busy)
            .corners(t.radius.container)
            .on_change(commit)
            .when_some(reorderable, TransferList::reorderable);
        let room = window.viewport_size() - gpui::size(px(2.0 * t.space.s4), px(2.0 * t.space.s4));
        let width = self
            .width
            .unwrap_or(px(DEFAULT_WIDTH * f32::from(window.rem_size())).min(room.width));
        let (body_id, apply_id, cancel_id) = (named("body"), named("apply"), named("cancel"));
        let surface_id = named("surface");
        let on_open_change = self.on_open_change;
        self.selector
            .trigger_label(trigger)
            .disabled(self.disabled)
            .loading(busy)
            .width(width)
            .bare_popup(width)
            .content(move |close, window, cx| {
                let t = cx.tokens();
                let scroll = scroll_handle(&body_id, window, cx);
                let footer = staged.then(|| {
                    let dismiss = close.clone();
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_end()
                        .gap(px(t.space.s2))
                        .p(px(t.space.s3))
                        .border_t(px(t.size.border_width))
                        .border_color(t.color.border.hsla())
                        .rounded_b(px(t.radius.container))
                        .bg(t.color.background_surface.hsla())
                        .child(
                            Button::new(cancel_id, cancel)
                                .variant(ButtonVariant::Ghost)
                                .size(ElementSize::Sm)
                                .on_click(move |_, window, cx| dismiss(window, cx)),
                        )
                        .child(
                            Button::new(apply_id, apply)
                                .variant(ButtonVariant::Primary)
                                .size(ElementSize::Sm)
                                .disabled(busy)
                                .loading(busy)
                                .on_click(move |_, window, cx| {
                                    if changed && let Some(on_change) = &on_apply {
                                        on_change(&shown, window, cx);
                                    }
                                    close(window, cx);
                                }),
                        )
                        .map(|footer| {
                            fade::publish_backdrop(t.color.background_surface, footer, cx)
                        })
                });
                div()
                    .id(surface_id)
                    .role(Role::Group)
                    .aria(move |node| {
                        if busy {
                            node.set_busy();
                        }
                    })
                    .flex()
                    .flex_col()
                    .max_h(room.height)
                    .child(
                        div()
                            .id(body_id)
                            .flex()
                            .flex_col()
                            .flex_auto()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&scroll)
                            .contain_scroll(&scroll)
                            .child(div().flex_none().child(list))
                            .show_scrollbar(&scroll),
                    )
                    .children(footer)
            })
            .on_open_change(move |open, window, cx| {
                if !open {
                    draft.update(cx, |draft, cx| {
                        draft.values = None;
                        cx.notify();
                    });
                }
                if let Some(on_open_change) = &on_open_change {
                    on_open_change(open, window, cx);
                }
            })
    }
}

/// Keeps `values` as the staged ones.
fn keep(draft: &Entity<Draft>, values: Vec<SharedString>, cx: &mut App) {
    draft.update(cx, |draft, cx| {
        draft.values = Some(values);
        cx.notify();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer_list_selector_builder() {
        let selector = TransferListSelector::new("columns", "Columns")
            .options([TransferListOption::new("name", "Name")])
            .value(["name"])
            .on_change(|_, _, _| {})
            .commit_behavior(TransferListCommitBehavior::Staged)
            .apply_label("Show them")
            .cancel_label("Never mind")
            .trigger_label("Name")
            .reorderable(Reorderable::new(|_, _, _| {}))
            .disabled(true)
            .loading(true)
            .width(px(320.0))
            .on_open_change(|_, _, _| {});
        assert_eq!(selector.value, ["name"]);
        assert_eq!(selector.commit_behavior, TransferListCommitBehavior::Staged);
        assert_eq!(selector.apply_label.as_deref(), Some("Show them"));
        assert_eq!(selector.cancel_label.as_deref(), Some("Never mind"));
        assert_eq!(selector.trigger_label.as_deref(), Some("Name"));
        assert!(selector.disabled && selector.loading);
        assert_eq!(selector.width, Some(px(320.0)));
        assert!(selector.on_change.is_some() && selector.on_open_change.is_some());
        assert!(selector.reorderable.is_some());
    }
}
