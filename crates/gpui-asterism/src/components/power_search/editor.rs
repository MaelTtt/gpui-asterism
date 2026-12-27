//! The popover a filter is edited in, as Astryx's
//! `PowerSearch/PowerSearchEditPopover.tsx`.

use std::{cell::Cell, rc::Rc};

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, Bounds, CursorStyle, DispatchPhase, ElementId, Entity, FocusHandle,
    HitboxBehavior, InteractiveElement as _, IntoElement, KeyBinding, MouseButton, MouseDownEvent,
    ParentElement as _, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window,
    base::{DeferredPopover, FocusTrapElement as _, GlobalState, actions::Cancel, input::Enter},
    canvas,
    prelude::FluentBuilder as _,
    px, relative,
};
use jiff::tz::TimeZone;

use super::{
    super::{
        Button, ButtonVariant, ElementSize, IconButton, PopoverPlacement, Selector, SelectorOption,
        TreeList, TreeListItem, TreeListVariant, drop_shadows,
        focus::ControlFocus,
        icon::{Glyph, IconSlot},
        padding_box,
        popover::{FOCUS_IN_FRAMES, Placed, capped, focus_first_tab_stop, toward},
        selector_field::named,
        tooltip::entrance,
    },
    config::{
        PowerSearchConfig, PowerSearchFilter, PowerSearchInput, PowerSearchOperator,
        PowerSearchValue,
    },
    draft::Draft,
    value_editor::{Edit, ValueEditor},
};
use crate::{
    container::{AlignsEdges, publish_scoped},
    fade,
    i18n::translate,
    mirror::{Div, div},
    scope::{scope, scoped_tokens},
    styled::LayerText as _,
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

const CONTEXT: &str = "PowerSearchEditor";

pub(super) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Cancel, Some(CONTEXT))]);
}

/// The width under which the controls of a filter wrap, and the least the
/// editor takes where the window has it (`CHIP_ROW_COLLAPSE` and
/// `popoverLayerStyles`).
const ROOMY: f32 = 400.0;
/// The widths of the field and the operator of a filter in a group.
const GROUP_FIELD_WIDTH: f32 = 200.0;
const GROUP_OPERATOR_WIDTH: f32 = 180.0;

/// A filter being added or edited.
struct Open {
    /// Tells the layers around the editor that it is open.
    _layer: DeferredPopover,
    /// Which filter is edited, or none for a new one.
    index: Option<usize>,
    draft: Draft,
    /// The text its field opens with, while the field and operator are
    /// these.
    opening: Option<(Draft, SharedString)>,
}

/// What a `PowerSearch` remembers about its editor.
pub(super) struct EditorState {
    open: Option<Open>,
    surface: FocusHandle,
    /// Around the field of the value.
    cell: FocusHandle,
    /// The field that last took focus as it showed, and for which draft.
    entered: Option<ElementId>,
    /// How many frames tried to move focus into the editor.
    tries: Rc<Cell<u8>>,
    /// Whether the pointer went down on the Apply button while disabled.
    pressed: Rc<Cell<bool>>,
    /// The number the last draft got.
    last_id: u64,
}

type Save = Rc<dyn Fn(Option<usize>, Option<PowerSearchFilter>, &mut Window, &mut App)>;
type Close = Rc<dyn Fn(&mut Window, &mut App)>;

/// The editor for one render.
#[derive(Clone)]
pub(super) struct Editor {
    pub(super) id: ElementId,
    pub(super) state: Entity<EditorState>,
    pub(super) config: Rc<PowerSearchConfig>,
    /// Takes the edited filter's place and the filter, or none to delete it.
    pub(super) on_save: Save,
    /// Puts focus back in the search field.
    pub(super) on_close: Close,
    pub(super) save_label: SharedString,
    pub(super) max_items: usize,
    pub(super) zone: Option<TimeZone>,
}

impl EditorState {
    pub(super) fn new(cx: &mut App) -> Self {
        Self {
            open: None,
            surface: cx.focus_handle(),
            cell: cx.focus_handle(),
            entered: None,
            tries: Rc::default(),
            pressed: Rc::default(),
            last_id: 0,
        }
    }

    pub(super) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Closes it where it is, for a filter that went away.
    pub(super) fn shut(&mut self) {
        self.open = None;
    }

    /// The place of the filter being edited.
    pub(super) fn edited(&self) -> Option<usize> {
        self.open.as_ref()?.index
    }
}

/// An id for `part` of the control `draft` is edited with, which another
/// field or operator does not share.
fn part_id(id: &ElementId, draft: &Draft, part: &str) -> ElementId {
    named(id, &format!("{part}-{}", draft.id))
}

fn message(key: &str, cx: &App) -> SharedString {
    translate(cx, &format!("@astryx.powersearch.editor.{key}"), &[])
}

impl Editor {
    fn show(&self, index: Option<usize>, draft: Draft, opening: SharedString, cx: &mut App) {
        let layer = GlobalState::register_deferred_popover(cx);
        self.state.update(cx, |state, cx| {
            state.open = Some(Open {
                _layer: layer,
                index,
                opening: (!opening.is_empty()).then(|| (draft.clone(), opening)),
                draft,
            });
            state.entered = None;
            cx.notify();
        });
    }

    /// Opens for a new filter of `field`, whose field for the value starts
    /// with `query`.
    pub(super) fn add(
        &self,
        field: &str,
        operator: Option<&str>,
        query: SharedString,
        cx: &mut App,
    ) {
        let Some(field) = self.config.field(field) else {
            return;
        };
        let id = self.next_id(cx);
        let mut draft = Draft::start(field, id);
        if let Some(operator) = operator {
            draft.operator = Some(operator.to_owned().into());
        }
        let input = draft.its_operator(&self.config).map(|o| &o.input);
        let is_plain = matches!(input, Some(PowerSearchInput::String { source: None }));
        if is_plain && !query.is_empty() {
            draft.value = Some(PowerSearchValue::String(query));
            self.show(None, draft, SharedString::default(), cx);
        } else {
            self.show(None, draft, query, cx);
        }
    }

    pub(super) fn edit(&self, index: usize, filter: PowerSearchFilter, cx: &mut App) {
        let draft = self
            .state
            .update(cx, |state, _| Draft::of(filter, &mut state.last_id));
        self.show(Some(index), draft, SharedString::default(), cx);
    }

    fn next_id(&self, cx: &mut App) -> u64 {
        self.state.update(cx, |state, _| {
            state.last_id += 1;
            state.last_id
        })
    }

    /// Closes it, and says which filter it was open for.
    pub(super) fn close(&self, window: &mut Window, cx: &mut App) -> Option<Option<usize>> {
        let open = self.state.update(cx, |state, cx| {
            cx.notify();
            state.open.take()
        })?;
        (self.on_close)(window, cx);
        Some(open.index)
    }

    fn finish(&self, filter: Option<PowerSearchFilter>, window: &mut Window, cx: &mut App) {
        if let Some(index) = self.close(window, cx) {
            (self.on_save)(index, filter, window, cx);
        }
    }

    /// Adds or changes the filter, if nothing is missing.
    fn save(&self, window: &mut Window, cx: &mut App) {
        let open = self.state.read(cx).open.as_ref();
        if let Some(filter) = open.and_then(|open| open.draft.complete(&self.config)) {
            self.finish(Some(filter), window, cx);
        }
    }

    /// Saves once the control that asked for it is done with its event, and
    /// with the focus.
    fn save_soon(&self, window: &mut Window, cx: &mut App) {
        let editor = self.clone();
        window.defer(cx, move |window, cx| editor.save(window, cx));
    }

    /// Saves what the Enter just pressed leaves in the fields.
    fn save_entered(&self, window: &mut Window, cx: &mut App) {
        let editor = self.clone();
        window.defer(cx, move |window, cx| {
            let open = editor.state.read(cx).open.as_ref();
            if open.is_some_and(|open| !open.draft.holds_rejected()) {
                editor.save(window, cx);
            }
        });
    }

    fn update(&self, path: &[usize], write: impl FnOnce(&mut Draft), cx: &mut App) {
        self.state.update(cx, |state, cx| {
            let draft = state.open.as_mut().and_then(|open| open.draft.at(path));
            if let Some(draft) = draft {
                write(draft);
                cx.notify();
            }
        });
    }

    /// Saves a filter whose operator, just chosen, takes no value.
    fn save_if_whole(&self, last: &Draft, window: &mut Window, cx: &mut App) {
        let open = self.state.read(cx).open.as_ref();
        let is_whole = open.is_some_and(|Open { draft, .. }| {
            let operator = draft.its_operator(&self.config);
            (&draft.field, &draft.operator) != (&last.field, &last.operator)
                && operator.is_some_and(|o| matches!(o.input, PowerSearchInput::Empty))
        });
        if is_whole {
            self.save_soon(window, cx);
        }
    }

    fn field_selector(&self, draft: &Draft, path: &[usize], cx: &App) -> Selector {
        let fields = self.config.fields.iter();
        let (editor, path, last) = (self.clone(), path.to_vec(), draft.clone());
        Selector::new(part_id(&self.id, draft, "field"), message("field", cx))
            .label_hidden(true)
            .options(fields.map(|f| SelectorOption::new(f.key.clone(), f.label.clone())))
            .value(draft.field.clone())
            .on_change(move |key, window, cx| {
                let Some(field) = editor.config.field(key) else {
                    return;
                };
                // The control keeps its id, and with it the focus.
                let next = Draft::start(field, last.id);
                editor.update(&path, |draft| *draft = next, cx);
                if path.is_empty() {
                    editor.save_if_whole(&last, window, cx);
                }
            })
    }

    fn operator_selector(
        &self,
        draft: &Draft,
        path: &[usize],
        label: &'static str,
        cx: &App,
    ) -> Selector {
        let operators = self.operators(draft).iter();
        let (editor, path, last) = (self.clone(), path.to_vec(), draft.clone());
        Selector::new(part_id(&self.id, draft, "operator"), message(label, cx))
            .label_hidden(true)
            .options(operators.map(|o| SelectorOption::new(o.key.clone(), o.label(cx))))
            .when_some(draft.operator.clone(), Selector::value)
            .on_change(move |key, window, cx| {
                let config = editor.config.clone();
                let Some(operator) = config.operator(&last.field, key) else {
                    return;
                };
                editor.update(&path, |draft| draft.compare(operator, &config), cx);
                if path.is_empty() {
                    editor.save_if_whole(&last, window, cx);
                }
            })
    }

    fn operators(&self, draft: &Draft) -> &[PowerSearchOperator] {
        let field = self.config.field(&draft.field);
        field.map_or(&[], |field| &field.operators)
    }

    /// The field for the value of `draft`, unless its operator takes none.
    fn value_editor(
        &self,
        draft: &Draft,
        path: &[usize],
        opening_query: SharedString,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let operator = draft.its_operator(&self.config)?;
        if matches!(
            operator.input,
            PowerSearchInput::Empty | PowerSearchInput::Nested
        ) {
            return None;
        }
        let edit: Edit = {
            let (editor, path) = (self.clone(), path.to_vec());
            Rc::new(move |write, saves, window, cx| {
                editor.update(&path, |draft| write(draft), cx);
                if saves && path.is_empty() {
                    editor.save_soon(window, cx);
                }
            })
        };
        let field = ValueEditor {
            id: self.value_id(draft),
            input: &operator.input,
            draft,
            opening_query,
            zone: self.zone.clone(),
            max_items: self.max_items,
            edit,
        };
        Some(field.render(window, cx))
    }

    /// The id of the field for the value: another field or operator gets a
    /// new one, without the text and the list of the last.
    fn value_id(&self, draft: &Draft) -> ElementId {
        let operator = draft.operator.as_deref().unwrap_or_default();
        let part = format!("value-{}-{operator}", draft.field);
        part_id(&self.id, draft, &part)
    }

    fn remove_button(&self, path: &[usize], draft: &Draft, cx: &App) -> impl IntoElement + use<> {
        let (editor, path) = (self.clone(), path.to_vec());
        IconButton::new(
            part_id(&self.id, draft, "remove"),
            message("removeFilter", cx),
            CloseIcon,
        )
        .variant(ButtonVariant::Ghost)
        .size(ElementSize::Sm)
        .on_click(move |_, _, cx| {
            let Some((index, group)) = path.split_last() else {
                return;
            };
            let index = *index;
            editor.update(group, |group| drop(group.filters.remove(index)), cx);
        })
    }

    /// The row that adds a filter to the group at `path`.
    fn add_row(&self, path: &[usize], draft: &Draft, cx: &App) -> TreeListItem {
        let label = message("addFilter", cx);
        let (editor, path) = (self.clone(), path.to_vec());
        let button = Button::new(part_id(&self.id, draft, "add"), label.clone())
            .variant(ButtonVariant::Ghost)
            .size(ElementSize::Sm)
            .on_click(move |_, _, cx| {
                let id = editor.next_id(cx);
                let first = editor.config.fields.first();
                if let Some(new) = first.map(|field| Draft::start(field, id)) {
                    editor.update(&path, |group| group.filters.push(new), cx);
                }
            });
        TreeListItem::new(format!("add-{}", draft.id), label).content(div().flex().child(button))
    }

    /// The rows of the filters in the group `draft` at `path`.
    fn group_rows(
        &self,
        draft: &Draft,
        path: &[usize],
        is_roomy: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<TreeListItem> {
        let mut rows = Vec::new();
        for (index, filter) in draft.filters.iter().enumerate() {
            let path = [path, &[index]].concat();
            let content = self.group_row(filter, &path, is_roomy, window, cx);
            let field = self.config.field(&filter.field);
            let label = field.map_or_else(|| filter.field.clone(), |f| f.label.clone());
            let mut row = TreeListItem::new(format!("filter-{}", filter.id), label)
                .content(content)
                .end_content(self.remove_button(&path, filter, cx))
                .expanded(true);
            if filter.is_group(&self.config) {
                row = row.items(self.group_rows(filter, &path, is_roomy, window, cx));
            }
            rows.push(row);
        }
        rows.push(self.add_row(path, draft, cx));
        rows
    }

    /// The controls of a filter in a group.
    fn group_row(
        &self,
        draft: &Draft,
        path: &[usize],
        is_roomy: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let gap = px(cx.tokens().space.s2);
        let has_operators = !self.operators(draft).is_empty();
        let value = self.value_editor(draft, path, SharedString::default(), window, cx);
        let sized = |width: f32| div().flex_none().w(px(width)).max_w_full();
        div()
            .flex()
            .items_center()
            .gap(gap)
            .when(!is_roomy, |this| this.flex_wrap())
            .child(sized(GROUP_FIELD_WIDTH).child(self.field_selector(draft, path, cx)))
            .when(has_operators, |this| {
                let selector = self.operator_selector(draft, path, "operator", cx);
                this.child(sized(GROUP_OPERATOR_WIDTH).child(selector))
            })
            .children(
                value.map(|value| div().flex_grow(2.0).flex_shrink(1.0).min_w_0().child(value)),
            )
    }

    fn group(
        &self,
        draft: &Draft,
        is_roomy: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let operators = self.operators(draft);
        let operator = draft.its_operator(&self.config).or(operators.first());
        let label = operator.map_or_else(|| message("group", cx), |o| o.label(cx));
        let root = TreeListItem::new("group", label).expanded(true);
        let root = if operators.len() > 1 {
            root.content(self.operator_selector(draft, &[], "groupOperator", cx))
        } else {
            root
        };
        TreeList::new(part_id(&self.id, draft, "group"))
            .variant(TreeListVariant::LineGuides)
            .aria_label(message("group", cx))
            .item(root.items(self.group_rows(draft, &[], is_roomy, window, cx)))
    }

    /// The Apply button, which a click works on also while it is disabled for
    /// a number or a date still being typed: a field hands those over as it
    /// loses focus, which a press on a disabled button does not take.
    fn press_through(&self, is_incomplete: bool, button: Button, cx: &App) -> Div {
        let state = self.state.read(cx);
        let (surface, pressed) = (state.surface.clone(), state.pressed.clone());
        let (up, out) = (pressed.clone(), pressed.clone());
        let editor = self.clone();
        div()
            .capture_any_mouse_down(move |event, window, cx| {
                let presses = is_incomplete && event.button == MouseButton::Left;
                pressed.set(presses);
                if presses {
                    window.focus(&surface, cx);
                }
            })
            .on_mouse_up(MouseButton::Left, move |_, window, _| {
                if !up.take() {
                    return;
                }
                // The field learns that it lost focus from the next frame
                // drawn.
                let editor = editor.clone();
                window.refresh();
                window.on_next_frame(move |window, _| {
                    window.refresh();
                    window.on_next_frame(move |window, cx| editor.save(window, cx));
                });
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, _| out.set(false))
            .child(button)
    }

    fn footer(&self, draft: &Draft, is_new: bool, cx: &App) -> impl IntoElement + use<> {
        let t = cx.tokens();
        let (delete, cancel, save) = (self.clone(), self.clone(), self.clone());
        let is_incomplete = draft.complete(&self.config).is_none();
        let button = |part: &str, label: SharedString, variant: ButtonVariant| {
            Button::new(named(&self.id, part), label)
                .variant(variant)
                .size(ElementSize::Sm)
        };
        let delete = (!is_new).then(|| {
            button("delete", message("delete", cx), ButtonVariant::Ghost)
                .on_click(move |_, window, cx| delete.finish(None, window, cx))
        });
        div()
            .flex()
            .justify_between()
            .gap(px(t.space.s2))
            .p(px(t.space.s3))
            .pt_0()
            .child(div().children(delete))
            .child(
                div()
                    .flex()
                    .gap(px(t.space.s2))
                    .child(
                        button("cancel", message("cancel", cx), ButtonVariant::Ghost).on_click(
                            move |_, window, cx| {
                                cancel.close(window, cx);
                            },
                        ),
                    )
                    .child(
                        self.press_through(
                            is_incomplete,
                            button("save", self.save_label.clone(), ButtonVariant::Primary)
                                .disabled(is_incomplete)
                                .on_click(move |_, window, cx| save.save(window, cx)),
                            cx,
                        ),
                    ),
            )
    }

    /// Moves focus to the field for the value as the editor opens and each
    /// time there is another, or to the editor itself if it has none.
    fn take_focus(&self, field: Option<ElementId>, window: &mut Window, cx: &mut App) {
        let state = self.state.read(cx);
        let (surface, cell, tries) = (
            state.surface.clone(),
            state.cell.clone(),
            state.tries.clone(),
        );
        let entered = field.clone().unwrap_or_else(|| named(&self.id, "surface"));
        let opens = state.entered.is_none();
        if state.entered.as_ref() != Some(&entered) {
            self.state
                .update(cx, |state, _| state.entered = Some(entered));
            if opens || field.is_some() {
                tries.set(0);
                let target = if field.is_some() { &cell } else { &surface };
                window.focus(target, cx);
            }
        }
        if cell.is_focused(window) && tries.get() < FOCUS_IN_FRAMES {
            tries.set(tries.get() + 1);
            focus_first_tab_stop(cell, None, tries, window, cx);
            window.request_animation_frame();
        }
    }

    /// Its surface while it is open, placed under the search field, and
    /// named `label` if it edits a filter.
    pub(super) fn surface(
        &self,
        placed: &Placed,
        step: f32,
        label: Option<SharedString>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let open = self.state.read(cx).open.as_ref();
        let open = open.map(|open| (open.draft.clone(), open.index, open.opening.clone()));
        let entering = entrance(self.id.clone(), open.is_some(), step, window, cx);
        let (draft, index, opening) = open?;

        let t = cx.tokens();
        let room = window.viewport_size() - gpui::size(px(2.0 * t.space.s4), px(2.0 * t.space.s4));
        let width = placed.trigger_width(cx).max(px(ROOMY)).min(room.width);
        let is_roomy = width >= px(ROOMY);
        let gap = px(t.space.s2);

        let operator = draft.its_operator(&self.config);
        let input = operator.map(|operator| &operator.input);
        let is_group = matches!(input, Some(PowerSearchInput::Nested));
        let is_empty = matches!(input, Some(PowerSearchInput::Empty));
        let has_two = matches!(input, Some(PowerSearchInput::DateTime));
        let operators = self.operators(&draft).len();
        let field_selector = div()
            .flex_grow(1.0)
            .flex_shrink(1.0)
            .min_w_0()
            .child(self.field_selector(&draft, &[], cx));
        let opening = opening
            .filter(|(first, _)| (&first.field, &first.operator) == (&draft.field, &draft.operator))
            .map(|(_, query)| query);
        let value = self.value_editor(&draft, &[], opening.unwrap_or_default(), window, cx);
        self.take_focus(value.is_some().then(|| self.value_id(&draft)), window, cx);
        let state = self.state.read(cx);
        let (surface, cell) = (state.surface.clone(), state.cell.clone());

        let controls = if is_group {
            div()
                .flex()
                .flex_col()
                .gap(gap)
                .child(div().flex().child(field_selector))
                .child(self.group(&draft, is_roomy, window, cx))
        } else {
            div()
                .flex()
                .gap(gap)
                .when(!is_roomy || has_two, |this| this.flex_wrap())
                .child(field_selector)
                .when(operators > 1 || (operators > 0 && !is_empty), |this| {
                    let selector = self.operator_selector(&draft, &[], "operator", cx);
                    this.child(
                        div()
                            .flex_grow(1.0)
                            .flex_shrink(0.0)
                            .max_w_full()
                            .child(selector),
                    )
                })
                .children(value.map(|value| {
                    div()
                        .track_focus(&cell)
                        .flex_grow(2.0)
                        .flex_shrink(1.0)
                        .min_w_0()
                        .when(has_two, |this| this.flex_basis(relative(1.0)))
                        .child(value)
                }))
        };
        let content = div()
            .flex()
            .flex_col()
            .child(div().p(px(t.space.s4)).child(controls))
            .when(!is_empty, |this| {
                this.child(self.footer(&draft, index.is_none(), cx))
            })
            .into_any_element();
        let content = capped(
            named(&self.id, "content"),
            Some(content),
            room.height,
            px(0.0),
            window,
            cx,
        );

        let toward = toward(placed.side, cx);
        let step = (toward.0 * entering.step, toward.1 * entering.step);
        let radius = t.radius.container;
        let ring = ControlFocus::with_handle(surface.clone(), false, window);
        let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
            .into_iter()
            .partition(|shadow| shadow.inset);
        let (escape, enter) = (self.clone(), self.clone());
        let panel = div()
            .id(named(&self.id, "layer"))
            .key_context(CONTEXT)
            .occlude()
            .cursor(CursorStyle::Arrow)
            .when_some(label, |this, label| {
                this.role(Role::Dialog).aria_label(label)
            })
            .on_action(move |_: &Cancel, window, cx| {
                escape.close(window, cx);
            })
            .on_action(move |_: &Enter, window, cx| enter.save_entered(window, cx))
            .relative()
            .left(px(step.0))
            .top(px(step.1))
            .when(entering.opacity < 1.0, |this| {
                this.opacity(entering.opacity)
            })
            .flex()
            .flex_col()
            .w(width)
            .rounded(px(radius))
            .bg(t.color.background_popover.hsla())
            .layer_text(&t, window, cx)
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, [radius; 4], 0.0))
            })
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(0.0, [radius; 4]).shadow(inset))
            })
            .child(publish_scoped(
                AlignsEdges(false),
                fade::publish_backdrop(t.color.background_popover, content, cx),
            ))
            .child(placed.measure_layer())
            .children(ring.ring(&t, t.focus.outline_color, radius, 0.0))
            .focus_trap(named(&self.id, "trap"), &surface);
        let panel = scope(
            scoped_tokens(&t, Component::Popover, &[], cx),
            placed.exactly(panel, step),
        );
        Some(div().child(self.outside()).child(panel).into_any_element())
    }

    /// Closes the editor at a press outside it and the layers its controls
    /// open. Those cover the whole-window hitbox under it, which a press on
    /// the page reaches.
    fn outside(&self) -> impl IntoElement + use<> {
        let editor = self.clone();
        canvas(
            |_, window, _| {
                let window_bounds = Bounds::new(Point::default(), window.viewport_size());
                window.insert_hitbox(window_bounds, HitboxBehavior::Normal)
            },
            move |_, hitbox, window, _| {
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture
                        && hitbox.is_hovered_at(event.position, window)
                    {
                        editor.close(window, cx);
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }
}

/// The close icon in the color of the text around it.
#[derive(IntoElement)]
struct CloseIcon;

impl RenderOnce for CloseIcon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        IconSlot::Glyph(Glyph::Close).resolve(window, cx)
    }
}

/// The side an editor opens on.
pub(super) const SIDE: PopoverPlacement = PopoverPlacement::Below;
