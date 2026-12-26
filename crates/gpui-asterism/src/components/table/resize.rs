//! Resizing a table's columns (`useTableColumnResize`).

use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Duration};

use asterism_tokens::Tokens;
use gpui::{
    AccessibleAction, AnyElement, App, Context, CursorStyle, DispatchPhase, ElementId, Entity,
    FocusHandle, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Orientation, ParentElement as _, Pixels, Role, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled, Task, Window, accesskit::ActionData,
    base::TestSupportExt as _, canvas, prelude::FluentBuilder as _, px,
};

use crate::{
    components::focus::is_focus_visible,
    i18n,
    mirror::{div, is_rtl},
    theme::ColorExt as _,
};

use super::{ColumnResizeHandler, ColumnWidth, Table, body::TablePaintCtx};

/// How long after a table last scrolled sideways its resize hints stay
/// hidden (`useTableColumnResize.tsx`: `SCROLL_SETTLE_MS`).
const SCROLL_SETTLE: Duration = Duration::from_millis(120);

/// A resize handle's grab strip, on its column's trailing edge
/// (`useTableColumnResize.tsx`: `handleStyles`).
const RESIZE_HANDLE_WIDTH: f32 = 8.0;

/// `KEYBOARD_STEP` and `KEYBOARD_LARGE_STEP` in `useTableColumnResize.tsx`.
const RESIZE_KEY_STEP: f32 = 10.0;

const RESIZE_KEY_LARGE_STEP: f32 = 50.0;

/// One resizable column as a resize starts (`ColumnSnapshot`).
#[derive(Clone, Debug, PartialEq)]
struct ResizeSnapshot {
    key: SharedString,
    initial: f32,
    min: f32,
    max: f32,
}

/// The columns a resize moves (`DragState`).
#[derive(Clone, Debug)]
struct ResizeGesture {
    snapshots: Vec<ResizeSnapshot>,
    resize: usize,
    /// The column a proportional column hands its resize to.
    neighbor: Option<usize>,
    table_width: f32,
    /// The width of every track no drag moves, which the last column's
    /// remainder leaves out. Astryx's `computeColumnWidths` sums only the
    /// resizable snapshots, so a non-resizable column between resizable
    /// ones collapses to nothing when a drag starts; this is the port's
    /// deliberate difference from it.
    fixed: f32,
}

impl ResizeGesture {
    /// Every resizable column's width once the boundary moves by `delta`
    /// (`computeColumnWidths`): a proportional column trades width with its
    /// neighbor, any other takes it within its limits, and the last column
    /// gets what remains of the table, less the fixed tracks' width.
    fn widths(&self, delta: f32) -> Vec<f32> {
        let mut widths: Vec<f32> = self.snapshots.iter().map(|s| s.initial).collect();
        let Some(this) = self.snapshots.get(self.resize) else {
            return widths;
        };
        if let Some(n) = self.neighbor {
            let neighbor = &self.snapshots[n];
            let delta = delta
                .min(neighbor.initial - neighbor.min)
                .max(this.min - this.initial);
            widths[n] = neighbor.initial - delta;
            widths[self.resize] = this.initial + delta;
        } else {
            widths[self.resize] = (this.initial + delta).max(this.min).min(this.max);
        }
        if let Some(last) = self.snapshots.len().checked_sub(1)
            && self.table_width > 0.0
        {
            let others: f32 = widths
                .iter()
                .enumerate()
                .filter(|&(i, _)| i != last)
                .map(|(_, w)| w)
                .sum();
            widths[last] = self.snapshots[last]
                .min
                .max(self.table_width - self.fixed - others);
        }
        widths
    }

    /// What a resize reports: every column's width but the last's, which
    /// fills the rest.
    fn updates(&self, widths: &[f32]) -> Vec<(SharedString, f32)> {
        let last = self.snapshots.len().saturating_sub(1);
        self.snapshots
            .iter()
            .zip(widths)
            .take(last)
            .map(|(s, &w)| (s.key.clone(), w))
            .collect()
    }
}

/// A drag in flight.
struct ResizeDrag {
    key: SharedString,
    /// The pointer's x when it pressed.
    start: f32,
    gesture: ResizeGesture,
    /// The widths the drag last reached, which the columns take meanwhile.
    widths: Vec<f32>,
}

impl ResizeDrag {
    /// The width the drag gave `key`'s column.
    fn width(&self, key: &SharedString) -> Option<f32> {
        let at = self.gesture.snapshots.iter().position(|s| s.key == *key)?;
        self.widths.get(at).copied()
    }

    /// The columns' widths with the pointer at `x`.
    fn widths_at(&self, x: Pixels) -> Vec<f32> {
        self.gesture
            .widths((f32::from(x) - self.start) * inline_sign())
    }
}

/// Which way along x a column grows: its end is on the left when the table
/// lies right to left (`getRTLMultiplier`).
fn inline_sign() -> f32 {
    if is_rtl() { -1.0 } else { 1.0 }
}

/// The table's and its columns' widths as last laid out, which a resize
/// starts from. `widths` are the resizable columns' rendered widths under
/// their keys; `fixed_widths` are the rendered widths of every track no
/// drag moves (a non-resizable column or a utility column) under its
/// track index, refilled each frame.
#[derive(Default)]
struct ResizeLayout {
    table_width: f32,
    widths: HashMap<SharedString, f32>,
    fixed_widths: HashMap<usize, f32>,
}

#[derive(Default)]
struct ColumnResizeState {
    drag: Option<ResizeDrag>,
    /// Whether the pointer is on the header row, which reveals every
    /// boundary (`--resize-hint`).
    header_hovered: bool,
    /// The column whose handle strip the pointer is on.
    hovered: Option<SharedString>,
    layout: Rc<RefCell<ResizeLayout>>,
    /// How far the table was scrolled sideways when last drawn.
    scrolled: Option<Pixels>,
    /// Runs while the table scrolls and until it settles. The columns then
    /// move under a still pointer, which asks for no hint
    /// (`--resize-hint-gate`).
    scrolling: Option<Task<()>>,
}

impl ColumnResizeState {
    fn follow_scroll(&mut self, scrolled: Pixels, cx: &mut Context<'_, Self>) {
        let last = self.scrolled.replace(scrolled);
        if last.is_none_or(|last| last == scrolled) {
            return;
        }
        self.scrolling = Some(cx.spawn(async move |state, cx| {
            cx.background_executor().timer(SCROLL_SETTLE).await;
            _ = state.update(cx, |state, cx| {
                state.scrolling = None;
                cx.notify();
            });
        }));
    }
}

/// A resizable column (`resizable` not `false`).
struct ResizeColumn {
    key: SharedString,
    min: f32,
    proportional: bool,
}

/// What every handle of one table shares.
pub(super) struct ResizePlan {
    table_id: ElementId,
    columns: Vec<ResizeColumn>,
    max: f32,
    requested: Vec<(SharedString, f32)>,
    layout: Rc<RefCell<ResizeLayout>>,
    state: Entity<ColumnResizeState>,
    on_end: ColumnResizeHandler,
}

impl Table {
    /// The last resizable column when it is proportional: it fills what the
    /// others leave, so it has no handle and keeps its width.
    pub(super) fn flexing_column(&self) -> Option<usize> {
        let last = self.columns.iter().rposition(|c| c.resizable)?;
        matches!(
            self.columns[last].effective_width(),
            ColumnWidth::Proportional { .. }
        )
        .then_some(last)
    }

    /// What the resize handles share, if the columns can be resized.
    pub(super) fn resize_plan(&self, window: &mut Window, cx: &mut App) -> Option<Rc<ResizePlan>> {
        let on_end = self.on_column_resize_end.clone()?;
        let columns: Vec<ResizeColumn> = self
            .columns
            .iter()
            .filter(|column| column.resizable)
            .map(|column| {
                let (own_min, proportional) = match column.effective_width() {
                    ColumnWidth::Proportional { min_width, .. } => (min_width, true),
                    ColumnWidth::Pixel(width) => (width, false),
                };
                ResizeColumn {
                    key: column.key.clone(),
                    min: self.resize_min_width.unwrap_or(own_min),
                    proportional,
                }
            })
            .collect();
        if columns.is_empty() {
            return None;
        }
        let state = window.use_keyed_state(
            (self.id.clone(), SharedString::from("column-resize")),
            cx,
            |_, _| ColumnResizeState::default(),
        );
        let layout = state.read(cx).layout.clone();
        Some(Rc::new(ResizePlan {
            table_id: self.id.clone(),
            columns,
            max: self.resize_max_width.unwrap_or(f32::INFINITY),
            requested: self.column_widths.clone(),
            layout,
            state,
            on_end,
        }))
    }

    /// The width set for each column, if any. While a drag is in flight
    /// every resizable column takes the width it reached; otherwise a
    /// resizable column takes the width asked for.
    pub(super) fn set_widths(&self, plan: Option<&ResizePlan>, cx: &App) -> Vec<Option<f32>> {
        let drag = plan.and_then(|plan| plan.state.read(cx).drag.as_ref());
        let flexing = self.flexing_column();
        self.columns
            .iter()
            .enumerate()
            .map(|(i, column)| {
                drag.and_then(|drag| drag.width(&column.key)).or_else(|| {
                    self.column_widths
                        .iter()
                        .find(|(key, _)| {
                            column.resizable && flexing != Some(i) && *key == column.key
                        })
                        .map(|&(_, width)| width)
                })
            })
            .collect()
    }
}

impl ResizePlan {
    /// Follows the pointer onto the header row and off it.
    pub(super) fn header_hover(&self) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
        let state = self.state.clone();
        move |hovered, _, cx| {
            state.update(cx, |state, cx| {
                if state.header_hovered != *hovered {
                    state.header_hovered = *hovered;
                    cx.notify();
                }
            });
        }
    }

    fn requested(&self, key: &SharedString) -> Option<f32> {
        self.requested
            .iter()
            .find(|(k, _)| k == key)
            .map(|&(_, w)| w)
    }

    fn column(&self, key: &SharedString) -> Option<&ResizeColumn> {
        self.columns.iter().find(|c| &c.key == key)
    }

    /// The width the column asked for, else the width it was laid out at.
    fn current(&self, key: &SharedString) -> Option<f32> {
        self.requested(key)
            .or_else(|| self.layout.borrow().widths.get(key).copied())
    }

    /// A resize of `key`'s boundary from the widths shown now.
    fn gesture(&self, key: &SharedString) -> Option<ResizeGesture> {
        let resize = self.columns.iter().position(|c| &c.key == key)?;
        let layout = self.layout.borrow();
        let snapshots = self
            .columns
            .iter()
            .map(|c| ResizeSnapshot {
                key: c.key.clone(),
                initial: self
                    .requested(&c.key)
                    .unwrap_or_else(|| layout.widths.get(&c.key).copied().unwrap_or(0.0).max(0.0)),
                min: c.min,
                max: self.max,
            })
            .collect();
        let neighbor = (self.columns[resize].proportional && resize + 1 < self.columns.len())
            .then_some(resize + 1);
        // The tracks a drag leaves alone keep their rendered width, which
        // the remainder then does not reach into.
        let fixed: f32 = layout.fixed_widths.values().sum();
        Some(ResizeGesture {
            snapshots,
            resize,
            neighbor,
            table_width: layout.table_width,
            fixed,
        })
    }

    fn commit(&self, gesture: &ResizeGesture, widths: &[f32], window: &mut Window, cx: &mut App) {
        let updates = gesture.updates(widths);
        if !updates.is_empty() {
            (self.on_end)(&updates, window, cx);
        }
    }

    /// Widens the column by `delta`, or narrows it, in one go.
    fn step(&self, key: &SharedString, delta: f32, window: &mut Window, cx: &mut App) {
        if let Some(gesture) = self.gesture(key) {
            self.commit(&gesture, &gesture.widths(delta), window, cx);
        }
    }

    fn focus(&self, key: &SharedString, window: &mut Window, cx: &mut App) -> FocusHandle {
        window
            .use_keyed_state(
                (
                    self.table_id.clone(),
                    SharedString::from(format!("resize-focus-{key}")),
                ),
                cx,
                |_, cx| cx.focus_handle(),
            )
            .read(cx)
            .clone()
    }
}

/// A column's resize separator, in its header cell: the keyboard's way to
/// resize it, as a WAI-ARIA window splitter. The pointer's strip and the
/// line it shows are in the table's resize overlay.
pub(super) fn render_resize_handle(
    plan: &Rc<ResizePlan>,
    key: SharedString,
    label: SharedString,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let focus = plan.focus(&key, window, cx);
    let Some(column) = plan.column(&key) else {
        return div().into_any_element();
    };
    let min = column.min;
    let max = plan.max;
    // Announced as Astryx does: the rendered width, else the width asked
    // for, else the minimum; an unbounded column announces the window's
    // width as a stand-in maximum, and its width in words.
    let rendered = plan
        .layout
        .borrow()
        .widths
        .get(&key)
        .copied()
        .filter(|w| *w > 0.0)
        .map(f32::round);
    let now = rendered.or(plan.requested(&key)).unwrap_or(min);
    let unbounded = !max.is_finite();
    let announced_max = if unbounded {
        f32::from(window.viewport_size().width).max(now).max(min)
    } else {
        max.max(now)
    };
    let label = i18n::translate(
        cx,
        "@astryx.table.columnResize.resizeColumn",
        &[("label", i18n::MessageArg::Text(label))],
    );
    let value_text = unbounded.then(|| {
        i18n::translate(
            cx,
            "@astryx.table.columnResize.widthValue",
            &[("width", i18n::MessageArg::Number(f64::from(now.round())))],
        )
    });
    let keys = plan.clone();
    let step_by = |delta: f32| {
        let (plan, key) = (plan.clone(), key.clone());
        move |_: Option<&ActionData>, window: &mut Window, cx: &mut App| {
            plan.step(&key, delta, window, cx);
        }
    };
    let (more, less) = (step_by(RESIZE_KEY_STEP), step_by(-RESIZE_KEY_STEP));
    div()
        .id((
            plan.table_id.clone(),
            SharedString::from(format!("resize-{key}")),
        ))
        .test_support()
        .track_focus(&focus.tab_stop(true))
        .role(Role::Splitter)
        .aria_label(label)
        .aria_orientation(Orientation::Vertical)
        .aria_numeric_value(f64::from(now))
        .aria_min_numeric_value(f64::from(min.min(now)))
        .aria_max_numeric_value(f64::from(announced_max))
        .when_some(value_text, |this, text| this.aria_value(text))
        .absolute()
        .top_0()
        .right_0()
        .h_full()
        .w(px(RESIZE_HANDLE_WIDTH))
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let modifiers = &event.keystroke.modifiers;
            if modifiers.control || modifiers.alt || modifiers.platform {
                return;
            }
            let step = if modifiers.shift {
                RESIZE_KEY_LARGE_STEP
            } else {
                RESIZE_KEY_STEP
            };
            let current = || keys.current(&key).unwrap_or(0.0);
            let delta = match event.keystroke.key.as_str() {
                "right" => inline_sign() * step,
                "left" => -inline_sign() * step,
                "home" => min - current(),
                "end" if max.is_finite() => max - current(),
                "end" => {
                    cx.stop_propagation();
                    return;
                }
                _ => return,
            };
            cx.stop_propagation();
            keys.step(&key, delta, window, cx);
        })
        .on_a11y_action(AccessibleAction::Increment, more)
        .on_a11y_action(AccessibleAction::Decrement, less)
        .into_any_element()
}

/// The table's resize layer, over its rows (`z-index: 1`): a column box
/// per track, with each resizable boundary's 8px strip and the line it
/// shows. The line is the header row's hint while the pointer is on the
/// header, and accent on its own strip, while its separator has keyboard
/// focus and, 2px wide, while it is dragged. `tracks` are the resizable
/// columns' tracks and keys, and whether each has a handle.
pub(super) fn render_resize_overlay(
    plan: &Rc<ResizePlan>,
    ctx: &TablePaintCtx,
    tracks: &[(usize, SharedString, bool)],
    scroll: &ScrollHandle,
    t: &Tokens,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let total = ctx.tracks.len();
    // A column that becomes resizable, hides or moves must not leave its
    // old track's width behind: this frame's paint measures them again.
    plan.layout.borrow_mut().fixed_widths.clear();
    plan.state
        .update(cx, |state, cx| state.follow_scroll(scroll.offset().x, cx));
    let state = plan.state.read(cx);
    let dragged = state.drag.as_ref().map(|d| d.key.clone());
    let at_rest = state.scrolling.is_none();
    let header_hovered = state.header_hovered && at_rest;
    let hovered = state.hovered.clone().filter(|_| at_rest);
    let accent = t.color.accent.hsla();
    let hint = t.color.border.hsla();
    let mut columns = Vec::with_capacity(total);
    for track in 0..total {
        let resizable = tracks.iter().find(|(i, _, _)| *i == track);
        let mut column = ctx.apply_track(div().relative().h_full(), track, 1);
        // Every track publishes its rendered width: a resizable one under
        // its key, the next resize starts from; a track no drag moves under
        // its index, which the next gesture's remainder leaves out.
        let layout = plan.layout.clone();
        match resizable {
            Some((_, key, _)) => {
                let key = key.clone();
                column = column.child(
                    canvas(
                        move |bounds, _, _| {
                            layout
                                .borrow_mut()
                                .widths
                                .insert(key, f32::from(bounds.size.width));
                        },
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .size_full(),
                );
            }
            None => {
                column = column.child(
                    canvas(
                        move |bounds, _, _| {
                            layout
                                .borrow_mut()
                                .fixed_widths
                                .insert(track, f32::from(bounds.size.width));
                        },
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .size_full(),
                );
            }
        }
        if let Some((_, key, true)) = resizable {
            let key = key.clone();
            let focus = plan.focus(&key, window, cx);
            let dragging = dragged.as_ref() == Some(&key);
            // Without a drag, the pointer's strip; during one, only its own.
            let pointed = dragged.is_none() && hovered.as_ref() == Some(&key);
            let active = dragging || pointed || is_focus_visible(&focus, window);
            let strip_id: ElementId = (
                plan.table_id.clone(),
                SharedString::from(format!("resize-strip-{key}")),
            )
                .into();
            let on_hover = {
                let state = plan.state.clone();
                let key = key.clone();
                move |hovered: &bool, _: &mut Window, cx: &mut App| {
                    state.update(cx, |s, cx| {
                        if *hovered {
                            s.hovered = Some(key.clone());
                        } else if s.hovered.as_ref() == Some(&key) {
                            s.hovered = None;
                        } else {
                            return;
                        }
                        cx.notify();
                    });
                }
            };
            // With column dividers the boundary is the divider's middle.
            let inset = if ctx.dividers.has_columns() && track + 1 < total {
                ctx.border_width * 0.5
            } else {
                0.0
            };
            let press = {
                let plan = plan.clone();
                move |event: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                    cx.stop_propagation();
                    window.prevent_default();
                    let Some(gesture) = plan.gesture(&key) else {
                        return;
                    };
                    let widths = gesture.widths(0.0);
                    let start = f32::from(event.position.x);
                    plan.state.update(cx, |s, cx| {
                        if s.drag.is_none() {
                            s.drag = Some(ResizeDrag {
                                key: key.clone(),
                                start,
                                gesture,
                                widths,
                            });
                            cx.notify();
                        }
                    });
                }
            };
            let line = div()
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .w(px(if dragging { 2.0 } else { 1.0 }))
                .map(|this| {
                    if active {
                        this.bg(accent)
                    } else {
                        this.when(header_hovered, |this| this.bg(hint))
                    }
                });
            column = column.child(
                div()
                    .id(strip_id)
                    .on_hover(on_hover)
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right(px(inset))
                    .w(px(RESIZE_HANDLE_WIDTH))
                    .cursor(CursorStyle::ResizeLeftRight)
                    .on_mouse_down(MouseButton::Left, press)
                    .child(line),
            );
        }
        columns.push(column.into_any_element());
    }

    let layout = plan.layout.clone();
    let measure_table = canvas(
        move |bounds, _, _| layout.borrow_mut().table_width = f32::from(bounds.size.width),
        |_, (), _, _| {},
    )
    .absolute()
    .size_full();

    // While a drag is in flight the window follows the pointer, and shows
    // the resize cursor wherever it goes.
    let follow = dragged.is_some().then(|| {
        let plan = plan.clone();
        canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                window.set_window_cursor_style(CursorStyle::ResizeLeftRight);
                let moved = plan.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    if event.pressed_button != Some(MouseButton::Left) {
                        // Let go outside the window: the drag ends where it
                        // got to.
                        let ended = moved.state.update(cx, |s, cx| {
                            let drag = s.drag.take()?;
                            cx.notify();
                            Some(drag)
                        });
                        if let Some(drag) = ended {
                            moved.commit(&drag.gesture, &drag.widths, window, cx);
                        }
                        return;
                    }
                    moved.state.update(cx, |s, cx| {
                        let Some(drag) = s.drag.as_mut() else {
                            return;
                        };
                        let widths = drag.widths_at(event.position.x);
                        if widths != drag.widths {
                            drag.widths = widths;
                            cx.notify();
                        }
                    });
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                        return;
                    }
                    let ended = plan.state.update(cx, |s, cx| {
                        let drag = s.drag.take()?;
                        cx.notify();
                        let widths = drag.widths_at(event.position.x);
                        Some((drag.gesture, widths))
                    });
                    if let Some((gesture, widths)) = ended {
                        plan.commit(&gesture, &widths, window, cx);
                    }
                });
            },
        )
        .absolute()
        .size_0()
    });

    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .flex_row()
        .child(measure_table)
        .children(columns)
        .children(follow)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(key: &str, initial: f32, min: f32) -> ResizeSnapshot {
        ResizeSnapshot {
            key: key.to_owned().into(),
            initial,
            min,
            max: f32::INFINITY,
        }
    }

    #[test]
    fn a_proportional_resize_trades_with_its_neighbor_within_both_floors() {
        let gesture = ResizeGesture {
            snapshots: vec![
                snapshot("a", 100.0, 60.0),
                snapshot("b", 100.0, 80.0),
                snapshot("c", 100.0, 60.0),
            ],
            resize: 0,
            neighbor: Some(1),
            table_width: 300.0,
            fixed: 0.0,
        };
        assert_eq!(gesture.widths(15.0), [115.0, 85.0, 100.0]);
        assert_eq!(gesture.widths(50.0), [120.0, 80.0, 100.0]);
        assert_eq!(gesture.widths(-70.0), [60.0, 140.0, 100.0]);
        assert_eq!(
            gesture.updates(&gesture.widths(15.0)),
            [("a".into(), 115.0), ("b".into(), 85.0)]
        );
    }

    #[test]
    fn a_direct_resize_clamps_and_the_last_column_takes_the_rest() {
        let mut gesture = ResizeGesture {
            snapshots: vec![snapshot("a", 120.0, 120.0), snapshot("b", 180.0, 60.0)],
            resize: 0,
            neighbor: None,
            table_width: 300.0,
            fixed: 0.0,
        };
        gesture.snapshots[0].max = 200.0;
        assert_eq!(gesture.widths(40.0), [160.0, 140.0]);
        assert_eq!(gesture.widths(-40.0), [120.0, 180.0]);
        // Past the maximum, and the last column keeps its own floor even
        // when the others overflow the table.
        assert_eq!(gesture.widths(500.0), [200.0, 100.0]);
        gesture.snapshots[0].max = f32::INFINITY;
        assert_eq!(gesture.widths(500.0), [620.0, 60.0]);
        // Resizing the last column itself leaves it the remainder.
        gesture.resize = 1;
        assert_eq!(gesture.widths(40.0), [120.0, 180.0]);
    }

    #[test]
    fn the_last_column_stays_clear_of_the_fixed_tracks() {
        // A 400px table with a 120px track no drag moves: the last
        // column takes 180px of the 280px left, not the whole remainder,
        // and keeps its own floor when the fixed track crowds it.
        let gesture = ResizeGesture {
            snapshots: vec![snapshot("a", 100.0, 60.0), snapshot("b", 100.0, 60.0)],
            resize: 0,
            neighbor: None,
            table_width: 400.0,
            fixed: 120.0,
        };
        assert_eq!(gesture.widths(20.0), [120.0, 160.0]);
        assert_eq!(gesture.widths(-20.0), [80.0, 200.0]);
        let mut crowded = gesture;
        crowded.fixed = 300.0;
        assert_eq!(crowded.widths(0.0), [100.0, 60.0]);
    }
}
