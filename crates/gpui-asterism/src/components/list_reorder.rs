//! Astryx's List reordering (`reorderable/createReorderable.ts`,
//! `List/listReorderEngine.tsx`, `List/ListReorderHandle.tsx`,
//! `List/reorderModel.ts`): a handle at the end of each row that can move.
//! A mouse drags it: the rows stay still while an insertion line marks where
//! the row would land. A click, Space or Enter turns on reorder mode, where
//! the arrow keys move the row a place at a time and a hint below the handle
//! offers the same moves as buttons.

use std::{
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use asterism_tokens::Tokens;
use gpui::{
    AnyElement, App, Bounds, ClickEvent, CursorStyle, DispatchPhase, ElementId, Entity,
    FocusHandle, InteractiveElement as _, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, Pixels, Point, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window,
    base::{
        Toggle,
        motion::{self, Transition},
    },
    canvas, fill, point,
    prelude::FluentBuilder as _,
    px, size,
};

use crate::mirror::div;

use super::{
    ItemAlign, Kbd, PopoverAlignment, PopoverPlacement,
    copied::announcement,
    focus::{is_focus_visible, outline},
    icon::{Glyph, current_color_icon},
    keyboard_hint::{FADE, anchored_hint, keys_below},
    popover::{Placed, place},
    scroll_chain::{Scroller, scroller_around},
};
use crate::{
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// How far a pointer's target reaches past the 1rem grip, to 24px and at
/// least 4px (`targetReach` in `internal/reorderHandle.stylex.ts`).
fn target_reach(grip: f32) -> f32 {
    ((24.0 - grip) / 2.0).max(4.0)
}
const HANDLE_RADIUS: f32 = 4.0;
/// A disabled handle outside an end slot dims itself as its row's label
/// does (`styles.shown`).
const DISABLED_OPACITY: f32 = 0.5;
/// The hint buttons' corner radius (`hintStyles.button`).
const HINT_BUTTON_RADIUS: f32 = 4.0;
/// `INSERTION_LINE_THICKNESS`.
const INSERTION_LINE: f32 = 2.0;
/// The dragged row's opacity (`MOVING_OPACITY` in `listReorderEngine.tsx`).
pub(super) const MOVING_OPACITY: f32 = 0.6;
/// How far a mouse moves before its press on a handle drags the row
/// (`MOUSE_DRAG_SLOP`).
const DRAG_SLOP: f32 = 4.0;
/// How often Astryx's autoscroll moves (`autoscroll.tickMs` in
/// `motion/uikit/reorder.ts`). Here it moves by as much on every frame.
const AUTOSCROLL_TICK: Duration = Duration::from_millis(20);
/// A frame that took longer counts as this long, so a stall does not throw
/// the rows on.
const LONGEST_FRAME: Duration = Duration::from_millis(50);
/// How far inside the edge autoscroll starts (`autoscroll.startInset`).
const AUTOSCROLL_INSET: f32 = 8.0;
/// Pixels per tick by how far the row's edge is past the container's
/// (`autoscroll.depths` and `stepsPt`).
const AUTOSCROLL_STEPS: [(f32, f32); 8] = [
    (-3.0, 2.0),
    (6.0, 2.0),
    (8.0, 3.0),
    (10.0, 3.0),
    (12.0, 4.0),
    (16.0, 6.0),
    (20.0, 8.0),
    (22.0, 10.0),
];

/// Pixels per autoscroll tick with the dragged row's edge `depth` past the
/// scroll edge, negative inside it (`autoscrollStep`).
fn autoscroll_step(depth: f32) -> f32 {
    let (first, last) = (AUTOSCROLL_STEPS[0], AUTOSCROLL_STEPS[7]);
    if depth < -AUTOSCROLL_INSET {
        return 0.0;
    }
    if depth <= first.0 {
        return first.1;
    }
    AUTOSCROLL_STEPS
        .windows(2)
        .find(|pair| depth <= pair[1].0)
        .map_or(last.1, |pair| {
            let ((d0, s0), (d1, s1)) = (pair[0], pair[1]);
            (s0 + (s1 - s0) * (depth - d0) / (d1 - d0)).round()
        })
}

type ReorderHandler = Rc<dyn Fn(&ReorderMove, &mut Window, &mut App)>;

/// A committed move of a reorderable [`List`](super::List)'s row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReorderMove {
    /// The row's [`ListItem::item_key`](super::ListItem::item_key).
    pub key: SharedString,
    /// Its index after the move, among all the list's rows.
    pub to: usize,
}

/// What makes a [`List`](super::List)'s rows reorderable, Astryx's
/// `createReorderable`.
///
/// Each row with an [`item_key`](super::ListItem::item_key) gets a reorder
/// handle at its end. A mouse drags the handle; a click, Space or Enter turns
/// on reorder mode, where the arrow keys move the row a place at a time and
/// Escape or another activation ends it.
///
/// ```no_run
/// # use gpui_asterism::*;
/// List::new("groceries")
///     .reorderable(Reorderable::new(|step, _, _| println!("{} to {}", step.key, step.to)))
///     .item(ListItem::new("milk", "Milk").item_key("milk"))
///     .item(ListItem::new("eggs", "Eggs").item_key("eggs"));
/// ```
#[derive(Clone)]
pub struct Reorderable {
    on_reorder: ReorderHandler,
    is_reorderable: Option<Rc<dyn Fn(&str) -> bool>>,
}

impl Reorderable {
    /// `on_reorder` is called once per committed move: a drop, or each move
    /// in reorder mode. Apply it by rendering the rows in their new order. A
    /// drop on the row's own place, or a cancelled drag, calls nothing.
    pub fn new(on_reorder: impl Fn(&ReorderMove, &mut Window, &mut App) + 'static) -> Self {
        Self {
            on_reorder: Rc::new(on_reorder),
            is_reorderable: None,
        }
    }

    /// Whether the row with `key` can move. A row it rejects shows no handle
    /// and keeps its place; a run of them at either end of the list bounds
    /// where the others can go.
    #[must_use]
    pub fn is_reorderable(mut self, is_reorderable: impl Fn(&str) -> bool + 'static) -> Self {
        self.is_reorderable = Some(Rc::new(is_reorderable));
        self
    }

    pub(super) fn can_move(&self, key: &str) -> bool {
        self.is_reorderable.as_ref().is_none_or(|f| f(key))
    }

    pub(super) fn report(&self, step: &ReorderMove, window: &mut Window, cx: &mut App) {
        (self.on_reorder)(step, window, cx);
    }
}

/// A list's reorder across frames.
#[derive(Default)]
struct ReorderState {
    /// The key of the row in reorder mode.
    mode: Option<SharedString>,
    /// Reorder mode's last move: up (-1), down (1), or none yet (0).
    last_step: isize,
    /// A mouse pressed on a handle, not yet past the drag slop.
    press: Option<Press>,
    drag: Option<Drag>,
    /// A drag just ended, so the click that ends it does not toggle the mode.
    took_drag: bool,
    /// Where the rows were last laid out, in order.
    rows: Vec<Bounds<Pixels>>,
    /// Where the list was last laid out.
    list: Option<Bounds<Pixels>>,
    /// What the list last read out.
    said: Option<SharedString>,
    /// A move was reported, and its row's place is not read out yet.
    moved: bool,
    /// A drop was reported, and whether the row moved is not read out yet.
    dropped: Option<Dropped>,
    /// Reorder mode's row is to scroll into view once laid out.
    reveals: bool,
    reveal_in: Option<Entity<Scroller>>,
}

struct Dropped {
    key: SharedString,
    from: usize,
    to: usize,
}

struct Press {
    key: SharedString,
    start: Point<Pixels>,
}

/// A row a mouse carries. The rows stay where they were when it picked the
/// row up.
struct Drag {
    key: SharedString,
    index: usize,
    rows: Vec<Bounds<Pixels>>,
    /// The rows that bound the drag: those without a handle at either end.
    fixed: Vec<bool>,
    /// The pointer's distance below the row's top when it picked it up.
    grab: f32,
    pointer: f32,
    /// The list's top when it picked the row up, and how far a scroll has
    /// moved the list down since.
    list_top: f32,
    scrolled: f32,
    /// The scroll container around the list.
    scroller: Option<Entity<Scroller>>,
    /// When the container last scrolled for the row near its edge.
    ticked: Option<Instant>,
}

impl Drag {
    /// How far each autoscroll tick moves the container for the row: down
    /// (positive) with its bottom near the container's, up near its top, 0
    /// elsewhere and where the container cannot move on (`stepFor`).
    fn autoscroll(&self, viewport: f32, cx: &App) -> f32 {
        let Some(scroller) = &self.scroller else {
            return 0.0;
        };
        let handle = &scroller.read(cx).handle;
        let (offset, max) = (handle.offset().y, handle.max_offset().y);
        let [edge_top, edge_bottom] = self.edges(viewport, cx);
        let top = self.top(viewport, cx);
        let bottom = top + f32::from(self.rows[self.index].size.height);
        if -offset < max {
            let step = autoscroll_step(bottom - edge_bottom);
            if step > 0.0 {
                return step;
            }
        }
        if offset < px(0.0) {
            return -autoscroll_step(edge_top - top);
        }
        0.0
    }

    /// The top and bottom of what shows of the scroll container, or of the
    /// window without one.
    fn edges(&self, viewport: f32, cx: &App) -> [f32; 2] {
        self.scroller.as_ref().map_or([0.0, viewport], |scroller| {
            let bounds = scroller.read(cx).handle.bounds();
            [
                f32::from(bounds.top()).max(0.0),
                f32::from(bounds.bottom()).min(viewport),
            ]
        })
    }

    fn model(&self) -> (Vec<ModelRow>, f32) {
        let rows: Vec<ModelRow> = self
            .rows
            .iter()
            .zip(&self.fixed)
            .map(|(bounds, &fixed)| ModelRow {
                top: f32::from(bounds.top()) + self.scrolled,
                height: f32::from(bounds.size.height),
                fixed,
            })
            .collect();
        let gap = match &rows[..] {
            [first, second, ..] => (second.top - first.top - first.height).max(0.0),
            _ => 0.0,
        };
        (rows, gap)
    }

    /// The dragged row's top: under the pointer, held by the scroll
    /// container's edges and the list's ends.
    fn top(&self, viewport: f32, cx: &App) -> f32 {
        let height = f32::from(self.rows[self.index].size.height);
        let end = |end: Option<f32>| end.unwrap_or(0.0) + self.scrolled;
        let [edge_top, edge_bottom] = self.edges(viewport, cx);
        let ends = [
            edge_top,
            edge_bottom,
            end(self.rows.first().map(|r| f32::from(r.top()))),
            end(self.rows.last().map(|r| f32::from(r.bottom()))),
        ];
        clamp_top(self.pointer - self.grab, height, ends)
    }

    /// The position the row would drop at.
    fn position(&self, viewport: f32, cx: &App) -> usize {
        let (rows, gap) = self.model();
        let center = self.top(viewport, cx) + rows[self.index].height / 2.0;
        drop_position(&rows, gap, self.index, center)
    }
}

/// A reorderable list's reorder for one frame, shared by its rows.
pub(super) struct Session {
    state: Entity<ReorderState>,
    /// Each row's key while it has a handle; a row without one stays put.
    keys: Vec<Option<SharedString>>,
    /// Each row's label, or its place where it has none.
    names: Vec<SharedString>,
    focus: Vec<Option<FocusHandle>>,
    on_reorder: ReorderHandler,
    hint: Placed,
    hint_opacity: f32,
}

impl Session {
    /// The reorder of the list `id`, whose rows have these keys and labels.
    pub(super) fn new(
        id: &ElementId,
        reorderable: Reorderable,
        rows: impl IntoIterator<Item = (Option<SharedString>, SharedString)>,
        window: &mut Window,
        cx: &mut App,
    ) -> Rc<Self> {
        let is_reorderable = reorderable.is_reorderable;
        let (keys, names): (Vec<Option<SharedString>>, Vec<SharedString>) = rows
            .into_iter()
            .enumerate()
            .map(|(index, (key, label))| {
                let key = key.filter(|key| is_reorderable.as_ref().is_none_or(|f| f(key)));
                let name = if label.trim().is_empty() {
                    let position = &[("position", (index + 1).into())];
                    translate(cx, "@astryx.list.reorderItemAt", position)
                } else {
                    label
                };
                (key, name)
            })
            .unzip();
        let root = Arc::new(id.clone());
        let state = window.use_keyed_state(
            ElementId::NamedChild(root.clone(), "reorder".into()),
            cx,
            |_, _| ReorderState::default(),
        );
        let mut focus = Vec::with_capacity(keys.len());
        for key in &keys {
            focus.push(key.as_ref().map(|key| {
                let id = ElementId::NamedChild(root.clone(), format!("reorder-{key}").into());
                window
                    .use_keyed_state(id, cx, |_, cx| cx.focus_handle())
                    .read(cx)
                    .clone()
            }));
        }
        // Reorder mode and a drag end when their row goes. Reorder mode
        // outlives its handle's focus: back on it, the arrows move the row.
        state.update(cx, |s, cx| {
            let index_of = |key: &SharedString| keys.iter().position(|k| k.as_ref() == Some(key));
            if std::mem::take(&mut s.moved)
                && let Some(index) = s.mode.as_ref().and_then(index_of)
            {
                s.said = Some(said_place(&names, index, cx));
                s.reveals = true;
            }
            if let Some(Dropped { key, from, to }) = s.dropped.take()
                && let Some(index) = index_of(&key)
            {
                // The app may keep the order.
                s.said = if index == to {
                    said_at(&names, "@astryx.list.reorderDropped", to, cx)
                } else {
                    said_at(&names, "@astryx.list.reorderCancelled", from, cx)
                };
            }
            if s.mode.as_ref().is_some_and(|key| index_of(key).is_none()) {
                s.mode = None;
            }
            if s.drag
                .as_ref()
                .is_some_and(|d| index_of(&d.key) != Some(d.index))
            {
                s.drag = None;
            }
        });
        let shown = state.read(cx).mode.is_some();
        let hint_id = ElementId::NamedChild(root, "reorder-hint".into());
        let hint_opacity = motion::transition(
            (hint_id.clone(), "fade"),
            f32::from(u8::from(shown)),
            Transition::new(FADE),
            window,
            cx,
        );
        // Astryx's anchored hint: below the handle's start, `--spacing-2`
        // from it.
        let gap = cx.tokens().space.s2;
        let hint = place(
            &hint_id,
            PopoverPlacement::Below,
            PopoverAlignment::Start,
            gap,
            window,
            cx,
        );
        Rc::new(Self {
            state,
            keys,
            names,
            focus,
            on_reorder: reorderable.on_reorder,
            hint,
            hint_opacity,
        })
    }

    /// The reorder of the row at `index`, while it has a handle.
    pub(super) fn row(self: &Rc<Self>, index: usize) -> Option<RowReorder> {
        Some(RowReorder {
            session: self.clone(),
            index,
            key: self.keys.get(index)?.clone()?,
            focus: self.focus.get(index)?.clone()?,
        })
    }

    /// Notes where the list laid out its `count` rows, its first children.
    pub(super) fn measure_rows(&self, children: &[Bounds<Pixels>], count: usize, cx: &mut App) {
        self.state.update(cx, |s, _| {
            if s.drag.is_none() {
                s.rows = children[..count.min(children.len())].to_vec();
            }
        });
    }

    /// The list's children: its `rows`, the dragged one drawn over the
    /// others where the pointer holds it, then the insertion line and the
    /// mode's hint.
    pub(super) fn arrange(
        self: &Rc<Self>,
        mut rows: Vec<AnyElement>,
        window: &Window,
        cx: &App,
    ) -> Vec<AnyElement> {
        let s = self.state.read(cx);
        if let (Some(drag), Some(list)) = (&s.drag, s.list)
            && drag.index < rows.len()
        {
            let viewport = f32::from(window.viewport_size().height);
            let top = drag.top(viewport, cx) - f32::from(list.top());
            // The rows stay still: the dragged row's place keeps its height.
            let place = div()
                .flex_none()
                .h(drag.rows[drag.index].size.height)
                .into_any_element();
            let row = std::mem::replace(&mut rows[drag.index], place);
            rows.push(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(top))
                    .flex()
                    .flex_col()
                    .child(row)
                    .into_any_element(),
            );
        }
        rows.push(self.overlay().into_any_element());
        rows.extend(self.hint_element(window, cx));
        if let Some(said) = s.said.clone() {
            rows.push(announcement("reorder-said".into(), said).into_any_element());
        }
        rows
    }

    /// The message `key` for the row at `index`, by its place.
    fn said_at(&self, key: &str, index: usize, cx: &App) -> Option<SharedString> {
        said_at(&self.names, key, index, cx)
    }

    fn index_of(&self, key: &SharedString) -> Option<usize> {
        self.keys.iter().position(|k| k.as_ref() == Some(key))
    }

    fn movable(&self) -> Vec<bool> {
        self.keys.iter().map(Option::is_some).collect()
    }

    /// Paints the insertion line and follows the mouse: fill the list with
    /// it, after its rows.
    fn overlay(self: &Rc<Self>) -> impl IntoElement + use<> {
        let state = self.state.clone();
        let session = self.clone();
        canvas(
            move |bounds, window, cx| {
                let s = state.read(cx);
                let scrolls = s.drag.is_some() || s.reveals;
                let scroller = scrolls.then(|| {
                    window.with_global_id("reorder-drag".into(), |path, window| {
                        scroller_around(path, window, cx)
                    })
                });
                state.update(cx, |s, _| {
                    s.list = Some(bounds);
                    if s.reveals {
                        s.reveal_in = scroller.clone().flatten();
                    }
                    let Some(drag) = &mut s.drag else { return };
                    drag.scroller = scroller.flatten();
                    let scrolled = f32::from(bounds.top()) - drag.list_top;
                    if scrolled != drag.scrolled {
                        // The row was placed for where the list was.
                        drag.scrolled = scrolled;
                        window.request_animation_frame();
                    }
                });
            },
            move |_, (), window, cx| session.paint(window, cx),
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// Scrolls the container around the list while the dragged row is near
    /// its edge, a step each frame.
    fn autoscroll(&self, viewport: f32, window: &Window, cx: &mut App) {
        let step = match &self.state.read(cx).drag {
            Some(drag) => drag.autoscroll(viewport, cx),
            None => return,
        };
        if step == 0.0 {
            self.state.update(cx, |s, _| {
                if let Some(drag) = &mut s.drag {
                    drag.ticked = None;
                }
            });
            return;
        }
        let state = self.state.clone();
        window.on_next_frame(move |_, cx| {
            let now = cx.background_executor().now();
            state.update(cx, |s, cx| {
                let Some(drag) = &mut s.drag else { return };
                let Some(scroller) = drag.scroller.clone() else {
                    return;
                };
                let since = drag.ticked.replace(now).map_or(AUTOSCROLL_TICK, |ticked| {
                    now.saturating_duration_since(ticked)
                });
                let ticks = since.min(LONGEST_FRAME).div_duration_f32(AUTOSCROLL_TICK);
                let (handle, view) = {
                    let scroller = scroller.read(cx);
                    (scroller.handle.clone(), scroller.view)
                };
                let from = handle.offset();
                let to = (from.y - px(step * ticks)).clamp(-handle.max_offset().y, px(0.0));
                handle.set_offset(point(from.x, to));
                // Where the list will be laid out, so its row keeps still
                // under the pointer.
                drag.scrolled += f32::from(to - from.y);
                if let Some(list) = &mut s.list {
                    list.origin.y += to - from.y;
                }
                cx.notify();
                App::notify(cx, view);
            });
        });
    }

    /// Scrolls the container around the list by the least that shows the row
    /// reorder mode just moved.
    fn reveal(&self, window: &Window, cx: &mut App) {
        let (row, scroller) = self.state.update(cx, |s, _| {
            let reveals = std::mem::take(&mut s.reveals);
            let row = s.mode.as_ref().filter(|_| reveals);
            let row = row.and_then(|key| s.rows.get(self.index_of(key)?).copied());
            (row, s.reveal_in.take())
        });
        let (Some(row), Some(scroller)) = (row, scroller) else {
            return;
        };
        let (handle, view) = {
            let scroller = scroller.read(cx);
            (scroller.handle.clone(), scroller.view)
        };
        let shown = handle.bounds();
        let step = if row.top() < shown.top() {
            shown.top() - row.top()
        } else {
            (shown.bottom() - row.bottom()).min(px(0.0))
        };
        if step == px(0.0) {
            return;
        }
        window.on_next_frame(move |_, cx| {
            let from = handle.offset();
            let to = (from.y + step).clamp(-handle.max_offset().y, px(0.0));
            handle.set_offset(point(from.x, to));
            cx.notify(view);
        });
    }

    fn paint(self: &Rc<Self>, window: &mut Window, cx: &mut App) {
        let viewport = f32::from(window.viewport_size().height);
        self.autoscroll(viewport, window, cx);
        self.reveal(window, cx);
        let s = self.state.read(cx);
        if let Some(line) = self.line(s, viewport, cx) {
            let accent = cx.tokens().color.accent.hsla();
            window.paint_quad(fill(line, accent).corner_radii(px(INSERTION_LINE / 2.0)));
        }
        if s.drag.is_some() {
            window.set_window_cursor_style(CursorStyle::ClosedHand);
        }
        let session = self.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture {
                session.pointer_moved(event, cx);
            }
        });
        let session = self.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                session.pointer_released(window, cx);
            }
        });
    }

    /// The insertion line: where a drag would drop its row, or the side of
    /// the row in reorder mode it last came in through (above it before a
    /// move).
    fn line(&self, s: &ReorderState, viewport: f32, cx: &App) -> Option<Bounds<Pixels>> {
        let (row, center) = if let Some(drag) = &s.drag {
            let (rows, gap) = drag.model();
            let center = line_center(&rows, gap, drag.index, drag.position(viewport, cx))?;
            (drag.rows[drag.index], center)
        } else {
            let index = self.index_of(s.mode.as_ref()?)?;
            let row = *s.rows.get(index)?;
            let down = s.last_step > 0;
            let neighbour = if down {
                s.rows.get(index + 1)
            } else {
                index.checked_sub(1).and_then(|i| s.rows.get(i))
            };
            let (top, bottom) = (f32::from(row.top()), f32::from(row.bottom()));
            let gap = neighbour.map_or(0.0, |n| {
                if down {
                    f32::from(n.top()) - bottom
                } else {
                    top - f32::from(n.bottom())
                }
                .max(0.0)
            });
            let center = if down {
                bottom + gap / 2.0
            } else {
                top - gap / 2.0
            };
            (row, center)
        };
        Some(Bounds::new(
            point(row.left(), px(center - INSERTION_LINE / 2.0)),
            size(row.size.width, px(INSERTION_LINE)),
        ))
    }

    /// A mouse move: past the slop, a press on a handle picks its row up.
    fn pointer_moved(&self, event: &MouseMoveEvent, cx: &mut App) {
        let fixed = bounds_of(&self.movable());
        self.state.update(cx, |s, cx| {
            if let Some(drag) = &mut s.drag {
                drag.pointer = f32::from(event.position.y);
                cx.notify();
                return;
            }
            let Some(press) = s.press.take() else {
                return;
            };
            if event.pressed_button != Some(MouseButton::Left) {
                return;
            }
            let moved = event.position - press.start;
            if f32::from(moved.x).hypot(f32::from(moved.y)) < DRAG_SLOP {
                s.press = Some(press);
                return;
            }
            let Some(index) = self.index_of(&press.key) else {
                return;
            };
            let Some(row) = s.rows.get(index) else {
                return;
            };
            // A drag ends reorder mode, keeping its moves.
            s.mode = None;
            s.said = self.said_at("@astryx.list.reorderPickedUp", index, cx);
            s.drag = Some(Drag {
                key: press.key,
                index,
                grab: f32::from(press.start.y - row.top()),
                rows: s.rows.clone(),
                fixed: fixed.clone(),
                pointer: f32::from(event.position.y),
                list_top: s.list.map_or(0.0, |list| f32::from(list.top())),
                scrolled: 0.0,
                scroller: None,
                ticked: None,
            });
            cx.notify();
        });
    }

    /// The mouse let go: a drag drops its row, reporting the move unless the
    /// row is back at its place.
    fn pointer_released(&self, window: &mut Window, cx: &mut App) {
        let viewport = f32::from(window.viewport_size().height);
        let moved = self.state.update(cx, |s, cx| {
            if s.press.take().is_some() {
                cx.notify();
            }
            let drag = s.drag.take()?;
            s.took_drag = true;
            cx.notify();
            let to = drag.position(viewport, cx);
            if to == drag.index {
                s.said = self.said_at("@astryx.list.reorderDropped", to, cx);
                return None;
            }
            s.dropped = Some(Dropped {
                key: drag.key.clone(),
                from: drag.index,
                to,
            });
            Some(ReorderMove { key: drag.key, to })
        });
        if let Some(moved) = moved {
            (self.on_reorder)(&moved, window, cx);
        }
    }

    /// Escape during a drag: the row goes back, and nothing is reported.
    fn cancel_drag(&self, cx: &mut App) {
        self.state.update(cx, |s, cx| {
            s.press = None;
            if let Some(drag) = s.drag.take() {
                s.said = self.said_at("@astryx.list.reorderCancelled", drag.index, cx);
                s.took_drag = true;
                cx.notify();
            }
        });
    }

    /// A handle activated without a drag: its row enters reorder mode, or
    /// leaves it.
    fn toggle_mode(&self, key: &SharedString, cx: &mut App) {
        let s = self.state.read(cx);
        if s.drag.is_some() {
            return;
        }
        if s.mode.as_ref() == Some(key) {
            self.end_mode(cx);
            return;
        }
        self.state.update(cx, |s, cx| {
            s.mode = Some(key.clone());
            s.last_step = 0;
            s.said = None;
            cx.notify();
        });
    }

    fn end_mode(&self, cx: &mut App) {
        self.state.update(cx, |s, cx| {
            if let Some(key) = s.mode.take() {
                s.said = self
                    .index_of(&key)
                    .and_then(|index| self.said_at("@astryx.list.reorderModeDone", index, cx));
                cx.notify();
            }
        });
    }

    /// Reorder mode's move: the row goes a place up (-1) or down (1), with
    /// one report. A move into a row that stays at either end is refused,
    /// and one past the list's end does nothing.
    fn step(&self, delta: isize, window: &mut Window, cx: &mut App) {
        let s = self.state.read(cx);
        if s.drag.is_some() {
            return;
        }
        let Some(key) = s.mode.clone() else {
            return;
        };
        let Some(index) = self.index_of(&key) else {
            return;
        };
        let Some(to) = index
            .checked_add_signed(delta)
            .filter(|&to| to < self.keys.len())
        else {
            return;
        };
        if bounds_of(&self.movable())[to] {
            self.state.update(cx, |s, cx| {
                s.said = self.said_at("@astryx.list.reorderRefused", to, cx);
                cx.notify();
            });
            return;
        }
        self.state.update(cx, |s, cx| {
            s.last_step = delta;
            s.moved = true;
            cx.notify();
        });
        (self.on_reorder)(&ReorderMove { key, to }, window, cx);
    }

    /// Reorder mode's hint while it shows or fades out: the moves and Done,
    /// as buttons that never take the focus from the handle.
    fn hint_element(self: &Rc<Self>, window: &Window, cx: &App) -> Option<AnyElement> {
        let shown = self.state.read(cx).mode.is_some();
        if !shown && self.hint_opacity <= 0.0 {
            return None;
        }
        let t = cx.tokens();
        let button = |id: &'static str, action: Rc<dyn Fn(&mut Window, &mut App)>| {
            div()
                .id(id)
                .role(Role::Button)
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(HINT_BUTTON_RADIUS))
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| action(window, cx))
        };
        let (up, down, done) = (self.clone(), self.clone(), self.clone());
        let keys = div()
            .flex()
            .items_center()
            .gap(px(t.space.s1))
            .mt(px(keys_below(&t).max(0.0)))
            .child(
                button(
                    "reorder-up",
                    Rc::new(move |window, cx| up.step(-1, window, cx)),
                )
                .aria_label(translate(cx, "@astryx.list.reorderMoveUp", &[]))
                .child(Kbd::new("up")),
            )
            .child(
                button(
                    "reorder-down",
                    Rc::new(move |window, cx| down.step(1, window, cx)),
                )
                .aria_label(translate(cx, "@astryx.list.reorderMoveDown", &[]))
                .child(Kbd::new("down")),
            )
            .child(
                button("reorder-done", Rc::new(move |_, cx| done.end_mode(cx)))
                    .aria_label(translate(cx, "@astryx.list.reorderDone", &[]))
                    .px(px(t.space.s1))
                    .child(translate(cx, "@astryx.list.reorderDone", &[])),
            );
        anchored_hint(
            &self.hint,
            self.hint_opacity,
            true,
            [keys.into_any_element()],
            window,
            cx,
        )
    }
}

/// The message `key` for the row at `index` of those with these `names`.
fn said_at(names: &[SharedString], key: &str, index: usize, cx: &App) -> Option<SharedString> {
    Some(translate(
        cx,
        key,
        &[
            ("label", names.get(index)?.clone().into()),
            ("position", (index + 1).into()),
            ("total", names.len().into()),
        ],
    ))
}

/// Where the row at `index` is among rows with these `names`.
fn said_place(names: &[SharedString], index: usize, cx: &App) -> SharedString {
    let previous = index.checked_sub(1).and_then(|index| names.get(index));
    let next = names.get(index + 1);
    let key = match (previous, next) {
        (None, _) => "@astryx.list.reorderPlaceTop",
        (_, None) => "@astryx.list.reorderPlaceEnd",
        _ => "@astryx.list.reorderPlace",
    };
    let name = |name: Option<&SharedString>| name.cloned().unwrap_or_default().into();
    translate(
        cx,
        key,
        &[
            ("label", name(names.get(index))),
            ("position", (index + 1).into()),
            ("total", names.len().into()),
            ("previous", name(previous)),
            ("next", name(next)),
        ],
    )
}

/// A row's part in its list's reorder, for a row with a handle.
pub(super) struct RowReorder {
    session: Rc<Session>,
    index: usize,
    key: SharedString,
    focus: FocusHandle,
}

impl RowReorder {
    /// Whether a mouse is pressed on this row's handle, not dragging yet. The
    /// row shows its pressed state, as CSS `:active` reaches the handle's
    /// ancestors.
    pub(super) fn is_pressed(&self, cx: &App) -> bool {
        self.session
            .state
            .read(cx)
            .press
            .as_ref()
            .is_some_and(|p| p.key == self.key)
    }

    /// Whether a drag carries this row: it is drawn dimmed, over the
    /// others, with a background.
    pub(super) fn is_dragged(&self, cx: &App) -> bool {
        self.session
            .state
            .read(cx)
            .drag
            .as_ref()
            .is_some_and(|d| d.index == self.index)
    }

    /// The row's handle, Astryx's `ListReorderHandle`, named after the row's
    /// `label`. `in_row` is the row's align when the handle is the row's own
    /// last child, as it is without end content; with end content it ends
    /// the end slot. It reaches into the row's inline end inset `inset_end`.
    pub(super) fn handle(
        &self,
        label: &SharedString,
        disabled: bool,
        in_row: Option<ItemAlign>,
        inset_end: f32,
        t: &Tokens,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let c = &t.color;
        let s = self.session.state.read(cx);
        let in_mode = s.mode.as_ref() == Some(&self.key);
        let dragging = s.drag.is_some();
        let visible = !disabled && is_focus_visible(&self.focus, window);
        let color = if disabled {
            c.icon_disabled
        } else {
            c.icon_secondary
        }
        .hsla();
        let name = if label.trim().is_empty() {
            translate(
                cx,
                "@astryx.list.reorderHandleAt",
                &[("position", (self.index + 1).into())],
            )
        } else {
            translate(
                cx,
                "@astryx.list.reorderHandle",
                &[("label", label.clone().into())],
            )
        };
        // The grip: the theme's `drag` icon at the `sm` size, in a 1rem box
        // (no theme maps the `list-reorder-handle` slot).
        let grip = f32::from(window.rem_size());
        let reach = target_reach(grip);
        let icon = current_color_icon(Glyph::Drag.of(cx.theme().astryx().icons), grip, 0.0);
        let cursor = if disabled {
            CursorStyle::Arrow
        } else if dragging {
            CursorStyle::ClosedHand
        } else {
            CursorStyle::OpenHand
        };

        let press = (self.session.clone(), self.key.clone(), self.focus.clone());
        let keys = (self.session.clone(), self.key.clone());
        let change = (self.session.clone(), self.key.clone(), self.focus.clone());
        Toggle::new(ElementId::Name(
            format!("reorder-handle-{}", self.key).into(),
        ))
        .track_focus(&self.focus)
        .pressed(in_mode)
        .disabled(disabled)
        .accessibility_label(name)
        .aria_description(translate(cx, "@astryx.list.reorderHint", &[]))
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(grip))
        // Clear of the row's end by its target's reach, less the row's own
        // inset, so a list that clips never cuts the target or its ring.
        .mr(px((reach - inset_end).max(0.0)))
        .rounded(px(HANDLE_RADIUS))
        .text_color(color)
        .map(|this| match in_row {
            None | Some(ItemAlign::Center) => this.self_center(),
            Some(ItemAlign::Start) => this.self_start(),
            // Astryx centers it on the label's first line with
            // `calc((var(--text-body-leading) - 1rem) / 2)`, but the leading
            // token is unitless, so the declaration is invalid and its top
            // margin computes to 0: the handle's top meets the content's.
            Some(ItemAlign::FirstLine) => this.self_start().mt_0(),
        })
        .when(in_row.is_some(), |this| {
            this.ml_auto()
                .when(disabled, |this| this.opacity(DISABLED_OPACITY))
        })
        .cursor(cursor)
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            // The handle takes its own press: the row under it neither
            // presses nor takes the focus.
            cx.stop_propagation();
            if disabled {
                return;
            }
            let (session, key, focus) = &press;
            window.focus(focus, cx);
            session.state.update(cx, |s, cx| {
                s.took_drag = false;
                s.press = Some(Press {
                    key: key.clone(),
                    start: event.position,
                });
                cx.notify();
            });
        })
        .on_key_down(move |event, window, cx| {
            let modifiers = &event.keystroke.modifiers;
            if disabled || modifiers.control || modifiers.alt || modifiers.platform {
                return;
            }
            let (session, key) = &keys;
            let s = session.state.read(cx);
            let (in_mode, dragging) = (s.mode.as_ref() == Some(key), s.drag.is_some());
            match event.keystroke.key.as_str() {
                "escape" if dragging => session.cancel_drag(cx),
                "escape" if in_mode => session.end_mode(cx),
                "up" if in_mode => session.step(-1, window, cx),
                "down" if in_mode => session.step(1, window, cx),
                _ => return,
            }
            cx.stop_propagation();
        })
        .on_change(move |_, event, window, cx| {
            let (session, key, focus) = &change;
            let took_drag = session
                .state
                .update(cx, |s, _| std::mem::take(&mut s.took_drag));
            // A click that ends a drag does not toggle the mode.
            if took_drag && matches!(event, ClickEvent::Mouse(_)) {
                return;
            }
            session.toggle_mode(key, cx);
            window.focus(focus, cx);
        })
        // Reorder mode fills the target, an invisible square round the
        // grip, as a pressed toggle button, under the grip.
        .when(in_mode, |this| {
            this.child(
                div()
                    .absolute()
                    .top(px(-reach))
                    .right(px(-reach))
                    .bottom(px(-reach))
                    .left(px(-reach))
                    .rounded(px(HANDLE_RADIUS))
                    .bg(c.overlay_pressed.hsla()),
            )
        })
        .child(icon)
        // The ring's outer edge is the target's edge, clear of the grip.
        .when(visible, |this| {
            this.child(outline(
                t,
                t.focus.outline_color,
                [HANDLE_RADIUS; 4],
                [0.0; 4],
                reach - t.focus.outline_width,
            ))
        })
        .when(in_mode, |this| {
            this.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size(px(grip))
                    .child(self.session.hint.measure_trigger(true)),
            )
        })
        .into_any_element()
    }
}

/// One row of [`drop_position`]'s model: its top, its height, and whether it
/// stays put.
#[derive(Clone, Copy, Debug)]
struct ModelRow {
    top: f32,
    height: f32,
    fixed: bool,
}

/// The positions `dragged` can take: all but those of the fixed rows that
/// end the list (`movableRange`). A fixed row in the middle is passed over.
fn movable_range(rows: &[ModelRow], dragged: usize) -> (usize, usize) {
    let mut start = 0;
    while start < dragged && rows[start].fixed {
        start += 1;
    }
    let mut end = rows.len() - 1;
    while end > dragged && rows[end].fixed {
        end -= 1;
    }
    (start, end)
}

/// The position the dragged row proposes for its `center` (`dropPosition`):
/// a row below changes places once the center passes that row's far edge
/// less the dragged row's height, never before its near edge; a row above
/// mirrors it. Boundaries sit in the middle of a gap.
fn drop_position(rows: &[ModelRow], gap: f32, dragged: usize, center: f32) -> usize {
    let height = rows[dragged].height;
    let position = rows
        .iter()
        .enumerate()
        .filter(|&(index, row)| {
            let boundary = if index < dragged {
                (row.top + height).min(row.top + row.height) + gap / 2.0
            } else {
                (row.top + row.height - height).max(row.top) - gap / 2.0
            };
            index != dragged && boundary < center
        })
        .count();
    let (start, end) = movable_range(rows, dragged);
    position.clamp(start, end)
}

/// Where the insertion line's center sits for the dragged row at
/// `position` (`lineCenter`): in the gap before the row it would land
/// above, or after the one it would land below. None at its own place.
fn line_center(rows: &[ModelRow], gap: f32, dragged: usize, position: usize) -> Option<f32> {
    let target = rows.get(position)?;
    match position.cmp(&dragged) {
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Less => Some(target.top - gap / 2.0),
        std::cmp::Ordering::Greater => Some(target.top + target.height + gap / 2.0),
    }
}

/// The dragged row's top (`clampTop`), given the scroller's visible top and
/// bottom and the list's first row top and last row bottom: at the
/// scroller's edge it stops with its center on the edge, at the list's own
/// end with its edge there.
fn clamp_top(
    top: f32,
    height: f32,
    [scroll_top, scroll_bottom, list_top, list_bottom]: [f32; 4],
) -> f32 {
    let min = (scroll_top - height / 2.0).max(list_top);
    let max = (scroll_bottom - height / 2.0).min(list_bottom - height);
    top.max(min).min(max)
}

/// The rows that bound a move (`boundsOf`): the runs of rows without a
/// handle at either end of the list.
fn bounds_of(movable: &[bool]) -> Vec<bool> {
    let mut bounds = vec![false; movable.len()];
    for (i, _) in movable.iter().enumerate().take_while(|(_, m)| !**m) {
        bounds[i] = true;
    }
    for (i, _) in movable.iter().enumerate().rev().take_while(|(_, m)| !**m) {
        bounds[i] = true;
    }
    bounds
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(heights: &[f32], gap: f32) -> Vec<ModelRow> {
        let mut top = 0.0;
        heights
            .iter()
            .map(|&height| {
                let row = ModelRow {
                    top,
                    height,
                    fixed: false,
                };
                top += height + gap;
                row
            })
            .collect()
    }

    #[test]
    fn equal_rows_swap_at_half_a_row() {
        let rows = rows(&[44.0, 44.0, 44.0], 0.0);
        // Row 0's center starts at 22; it passes row 1 once past 44.
        assert_eq!(drop_position(&rows, 0.0, 0, 43.0), 0);
        assert_eq!(drop_position(&rows, 0.0, 0, 45.0), 1);
        assert_eq!(drop_position(&rows, 0.0, 0, 89.0), 2);
        // Moving up mirrors it.
        assert_eq!(drop_position(&rows, 0.0, 2, 89.0), 2);
        assert_eq!(drop_position(&rows, 0.0, 2, 87.0), 1);
    }

    #[test]
    fn a_short_row_passes_a_tall_one_below_at_its_height() {
        let rows = rows(&[44.0, 88.0], 0.0);
        // The boundary is the tall row's far edge less 44: 88.
        assert_eq!(drop_position(&rows, 0.0, 0, 87.0), 0);
        assert_eq!(drop_position(&rows, 0.0, 0, 89.0), 1);
    }

    #[test]
    fn fixed_rows_at_the_ends_bound_the_drop() {
        let mut model = rows(&[40.0, 40.0, 40.0, 40.0], 2.0);
        model[0].fixed = true;
        model[3].fixed = true;
        assert_eq!(drop_position(&model, 2.0, 1, -100.0), 1);
        assert_eq!(drop_position(&model, 2.0, 1, 500.0), 2);
        // A fixed row in the middle is passed over.
        let mut model = rows(&[40.0, 40.0, 40.0], 2.0);
        model[1].fixed = true;
        assert_eq!(drop_position(&model, 2.0, 0, 500.0), 2);
    }

    #[test]
    fn the_line_sits_in_the_gap_toward_the_drop() {
        let rows = rows(&[40.0, 40.0, 40.0], 2.0);
        assert_eq!(line_center(&rows, 2.0, 1, 1), None);
        assert_eq!(line_center(&rows, 2.0, 1, 0), Some(-1.0));
        assert_eq!(line_center(&rows, 2.0, 1, 2), Some(84.0 + 40.0 + 1.0));
    }

    #[test]
    fn a_dragged_row_stays_on_the_list() {
        let ends = [0.0, 800.0, 100.0, 300.0];
        assert_eq!(clamp_top(50.0, 40.0, ends), 100.0);
        assert_eq!(clamp_top(400.0, 40.0, ends), 260.0);
        assert_eq!(clamp_top(150.0, 40.0, ends), 150.0);
        // At the window's edge, its center stops on the edge.
        assert_eq!(clamp_top(-100.0, 40.0, [0.0, 800.0, -500.0, 300.0]), -20.0);
    }

    #[test]
    fn bounds_are_the_runs_without_a_handle_at_either_end() {
        assert_eq!(
            bounds_of(&[false, true, false, true, false, false]),
            [true, false, false, false, true, true]
        );
        assert_eq!(bounds_of(&[false, false]), [true, true]);
        assert_eq!(bounds_of(&[true, true]), [false, false]);
    }
}
