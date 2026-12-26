//! Rows that glide to their new places when a list gains, loses or reorders
//! some, as those of an Astryx `List` with `animatedLayout`.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    AnyElement, App, Bounds, ContentMask, Display, Element, ElementId, FlexDirection,
    GlobalElementId, Hsla, InspectorElementId, IntoElement, LayoutId, ParentElement as _, Pixels,
    Position, Style, Styled as _, Window, fill, point, px, size,
};
use gpui::{SharedString, div};

use crate::{
    fade::current_backdrop,
    theme::{ActiveTheme as _, ColorExt as _},
};

type Key = Option<SharedString>;

/// A row's place: its top from the list's, and its height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Place {
    top: f32,
    height: f32,
}

/// The change of rows the list is moving through.
struct Change {
    started: Instant,
    /// Where each row that stayed showed as the change came.
    from: HashMap<SharedString, Place>,
    /// The rows that cross others, drawn over them.
    crossing: Vec<SharedString>,
    /// The list's height as the change came.
    height: f32,
}

#[derive(Default)]
struct State {
    keys: Option<Vec<Key>>,
    /// Where each row showed in the last frame.
    shown: HashMap<SharedString, Place>,
    /// The list's laid out height in the last frame, and the one it showed.
    height: f32,
    shown_height: f32,
    top: f32,
    change: Option<Change>,
    /// The share of the change's way made, from 0 to 1.
    progress: f32,
    /// The crossing rows, waiting for the others to be drawn.
    above: Vec<(AnyElement, Bounds<Pixels>)>,
}

/// The motion of one list's rows.
pub(super) struct Glide {
    state: Rc<RefCell<State>>,
    backdrop: Hsla,
}

impl Glide {
    /// The motion of the list `id`, whose rows are now `keys`. It starts when
    /// they differ from the last frame's; under reduced motion rows are in
    /// their places at once.
    pub(super) fn new(id: &ElementId, keys: Vec<Key>, window: &mut Window, cx: &mut App) -> Self {
        let state = window
            .use_keyed_state(ElementId::from((id.clone(), "glide")), cx, |_, _| {
                Rc::new(RefCell::new(State::default()))
            })
            .read(cx)
            .clone();
        let motion = cx.tokens().motion;
        let now = cx.background_executor().now();
        {
            let mut state = state.borrow_mut();
            if cx.reduce_motion() {
                state.keys = Some(keys);
                state.change = None;
            } else {
                state.begin(keys, now);
            }
            if state.advance(now, motion.duration.medium, |p| motion.ease.r#move.ease(p)) {
                window.request_animation_frame();
            }
        }
        Self {
            state,
            backdrop: current_backdrop(cx).hsla(),
        }
    }

    /// The row `key`, in its place or on its way there.
    pub(super) fn row(&self, key: &Key, row: AnyElement) -> AnyElement {
        let Some(key) = key.clone() else {
            return row;
        };
        let state = self.state.borrow();
        let entering = state
            .change
            .as_ref()
            .is_some_and(|change| !change.from.contains_key(&key));
        let child = if entering {
            div()
                .flex()
                .flex_col()
                .flex_none()
                .opacity(state.progress.clamp(0.0, 1.0))
                .child(row)
                .into_any_element()
        } else {
            row
        };
        GlideRow {
            state: self.state.clone(),
            key,
            child: Some(child),
            shown: Cell::default(),
        }
        .into_any_element()
    }

    /// Draws the rows that cross others; place it after them.
    pub(super) fn above(&self) -> AnyElement {
        Above {
            state: self.state.clone(),
            backdrop: self.backdrop,
        }
        .into_any_element()
    }

    /// The list around the rows, whose height follows them, so what comes
    /// after it moves along.
    pub(super) fn list(&self, list: AnyElement) -> AnyElement {
        GlideList {
            state: self.state.clone(),
            child: list,
        }
        .into_any_element()
    }
}

impl State {
    fn begin(&mut self, keys: Vec<Key>, now: Instant) {
        let changed = self.keys.as_ref().is_some_and(|before| *before != keys);
        if changed {
            let known: HashMap<&SharedString, usize> = self
                .keys
                .iter()
                .flatten()
                .enumerate()
                .filter_map(|(i, key)| Some((key.as_ref()?, i)))
                .collect();
            let stayed: Vec<(&SharedString, usize)> = keys
                .iter()
                .flatten()
                .filter_map(|key| Some((key, *known.get(key)?)))
                .collect();
            let order: Vec<usize> = stayed.iter().map(|(_, before)| *before).collect();
            let crossing = out_of_order(&order)
                .into_iter()
                .map(|i| stayed[i].0.clone())
                .collect();
            let from = stayed
                .iter()
                .filter_map(|(key, _)| Some(((*key).clone(), *self.shown.get(*key)?)))
                .collect();
            self.change = Some(Change {
                started: now,
                from,
                crossing,
                height: self.shown_height,
            });
        }
        self.keys = Some(keys);
    }

    /// Moves the change on to `now`; whether it goes on after this frame.
    fn advance(&mut self, now: Instant, duration: Duration, ease: impl Fn(f32) -> f32) -> bool {
        self.above.clear();
        let Some(change) = &self.change else {
            return false;
        };
        let elapsed = now.saturating_duration_since(change.started);
        if elapsed >= duration {
            self.change = None;
            self.shown.clear();
            return false;
        }
        self.progress = ease(elapsed.as_secs_f32() / duration.as_secs_f32());
        true
    }

    /// Where the row `key`, laid out at `place`, shows now, and how much of
    /// it.
    fn show(&mut self, key: &SharedString, place: Place) -> (Place, bool) {
        let left = 1.0 - self.progress;
        let shown = match &self.change {
            Some(change) => match change.from.get(key) {
                Some(from) => Place {
                    top: place.top + (from.top - place.top) * left,
                    height: place.height,
                },
                None => Place {
                    top: place.top,
                    height: place.height * self.progress.clamp(0.0, 1.0),
                },
            },
            None => place,
        };
        self.shown.insert(key.clone(), shown);
        let crosses = self
            .change
            .as_ref()
            .is_some_and(|change| change.crossing.contains(key));
        (shown, crosses)
    }
}

/// The places in `order` outside its longest rising run: the fewest rows
/// that moved past the others.
fn out_of_order(order: &[usize]) -> Vec<usize> {
    // `ends[n]` is the place where the best run of `n + 1` rows ends.
    let mut ends: Vec<usize> = Vec::new();
    let mut before = vec![None; order.len()];
    for (i, value) in order.iter().enumerate() {
        let length = ends.partition_point(|&end| order[end] < *value);
        before[i] = length.checked_sub(1).map(|n| ends[n]);
        if length == ends.len() {
            ends.push(i);
        } else {
            ends[length] = i;
        }
    }
    let mut kept = vec![false; order.len()];
    let mut at = ends.last().copied();
    while let Some(i) = at {
        kept[i] = true;
        at = before[i];
    }
    (0..order.len()).filter(|&i| !kept[i]).collect()
}

struct GlideRow {
    state: Rc<RefCell<State>>,
    key: SharedString,
    /// Taken when it is drawn over the other rows.
    child: Option<AnyElement>,
    shown: Cell<Option<(Bounds<Pixels>, bool)>>,
}

impl GlideRow {
    /// Cuts a row that enters at the edge of the row gliding off it.
    fn mask(shown: Bounds<Pixels>, height: Pixels, window: &Window) -> Option<ContentMask<Pixels>> {
        (shown.size.height < height).then(|| {
            let around = window.content_mask().bounds;
            ContentMask {
                bounds: Bounds::from_corners(
                    point(around.left(), shown.top()),
                    point(around.right(), shown.bottom()),
                ),
            }
        })
    }
}

impl Element for GlideRow {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let child = self.child.as_mut().expect("drawn once");
        (child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let (offset, shown, crosses) = {
            let mut state = self.state.borrow_mut();
            let place = Place {
                top: f32::from(bounds.top()) - state.top,
                height: bounds.size.height.into(),
            };
            let (shown, crosses) = state.show(&self.key, place);
            (px(shown.top - place.top), shown, crosses)
        };
        let shown = Bounds::new(
            bounds.origin + point(px(0.0), offset),
            size(bounds.size.width, px(shown.height)),
        );
        self.shown.set(Some((shown, crosses)));
        let mask = Self::mask(shown, bounds.size.height, window);
        let child = self.child.as_mut().expect("drawn once");
        window.with_content_mask(mask, |window| {
            window.with_element_offset(point(px(0.0), offset), |window| {
                child.prepaint(window, cx);
            });
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let (Some(mut child), Some((shown, crosses))) = (self.child.take(), self.shown.get())
        else {
            return;
        };
        if crosses {
            self.state.borrow_mut().above.push((child, shown));
            return;
        }
        let mask = Self::mask(shown, bounds.size.height, window);
        window.with_content_mask(mask, |window| child.paint(window, cx));
    }
}

struct Above {
    state: Rc<RefCell<State>>,
    backdrop: Hsla,
}

impl Element for Above {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            position: Position::Absolute,
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let rows = std::mem::take(&mut self.state.borrow_mut().above);
        for (mut row, bounds) in rows {
            // A layer keeps the fill over the text of the rows below it.
            let paint = |window: &mut Window| {
                window.paint_quad(fill(bounds, self.backdrop));
                row.paint(window, cx);
            };
            #[cfg(feature = "gpui-fast")]
            window.paint_layer(bounds, paint);
            #[cfg(not(feature = "gpui-fast"))]
            window.paint_layer(paint);
        }
    }
}

struct GlideList {
    state: Rc<RefCell<State>>,
    child: AnyElement,
}

impl Element for GlideList {
    type RequestLayoutState = LayoutId;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, LayoutId) {
        let child = self.child.request_layout(window, cx);
        let mut style = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            ..Style::default()
        };
        let state = self.state.borrow();
        if let Some(change) = &state.change {
            // `height` is the one before the change in its first frame, when
            // none of the way is made yet.
            let height = change.height + (state.height - change.height) * state.progress;
            style.size.height = px(height.max(0.0)).into();
        }
        (window.request_layout(style, [child], cx), child)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut LayoutId,
        window: &mut Window,
        cx: &mut App,
    ) {
        let height = window.layout_bounds(*child).size.height;
        {
            let mut state = self.state.borrow_mut();
            state.top = bounds.top().into();
            state.height = height.into();
            state.shown_height = bounds.size.height.into();
        }
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut LayoutId,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(names: &[&str]) -> Vec<Key> {
        names
            .iter()
            .map(|name| Some(SharedString::from((*name).to_owned())))
            .collect()
    }

    #[test]
    fn the_fewest_rows_cross_the_others() {
        assert!(out_of_order(&[0, 1, 4]).is_empty());
        assert_eq!(out_of_order(&[1, 2, 3, 0]), [3], "the first sent last");
        assert_eq!(out_of_order(&[3, 0, 1, 2]), [0], "the last sent first");
        assert!(out_of_order(&[]).is_empty());
    }

    #[test]
    fn a_change_starts_where_the_rows_show() {
        let now = Instant::now();
        let second = Duration::from_secs(1);
        let mut state = State::default();
        let row = |top| Place { top, height: 10.0 };
        state.begin(keys(&["a", "b"]), now);
        assert!(!state.advance(now, second, |p| p), "nothing moves at first");
        state.show(&"a".into(), row(0.0));
        state.show(&"b".into(), row(10.0));

        state.begin(keys(&["b", "a", "c"]), now);
        assert!(state.advance(now + second / 2, second, |p| p));
        assert_eq!(state.show(&"b".into(), row(0.0)).0, row(5.0));
        assert_eq!(state.show(&"a".into(), row(10.0)).0, row(5.0));
        let entering = state.show(&"c".into(), row(20.0)).0;
        assert_eq!((entering.top, entering.height), (20.0, 5.0));

        // Sent back halfway, the rows start from there.
        let back = now + second / 2;
        state.begin(keys(&["a", "b"]), back);
        state.advance(back, second, |p| p);
        assert_eq!(state.show(&"b".into(), row(10.0)).0, row(5.0));
        assert!(!state.advance(back + second, second, |p| p));
        assert_eq!(state.show(&"b".into(), row(10.0)).0, row(10.0));
    }
}
