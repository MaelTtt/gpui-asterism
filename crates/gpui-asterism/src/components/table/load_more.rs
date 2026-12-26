//! The loading surface after a table's rows
//! (`Table/plugins/infiniteScroll/useTableInfiniteScroll.tsx`).

use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, Entity, FocusHandle, GlobalElementId,
    InspectorElementId, IntoElement as _, LayoutId, ParentElement as _, Pixels, ScrollHandle,
    SharedString, Styled as _, Window, canvas, point, px,
};

use crate::components::{
    Button,
    focus_within::{FocusWithin, focus_within},
};
use crate::{i18n, mirror::div, theme::ActiveTheme as _};

/// What asked a [`Table`](super::Table) for its next batch of rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableLoadTrigger {
    /// The end of the rows came into view.
    EndInView,
    /// The "Load more" button was pressed.
    Button,
}

pub(super) type LoadMoreHandler = Rc<dyn Fn(&TableLoadTrigger, &mut Window, &mut App)>;

/// What a table keeps of its loading surface between frames.
pub(super) struct Loading {
    /// Holds the surface, to know when the button has focus.
    surface: FocusHandle,
    /// The scroll area, which takes the focus of a button that goes away.
    region: FocusHandle,
    /// How many rows there were when the end in view last asked for more. It
    /// asks once per count: a batch on its way is not asked for twice, and
    /// one that failed waits for the button rather than failing in a loop.
    asked_at: Option<usize>,
}

impl Loading {
    /// `offered` is whether the surface shows in this frame. Also gives the
    /// scroll area's focus handle while it holds the focus handed to it.
    pub(super) fn track(
        table: &ElementId,
        offered: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> (Entity<Self>, Option<FocusHandle>) {
        let key: ElementId = (table.clone(), SharedString::from("loading")).into();
        let state = window.use_keyed_state(key, cx, |_, cx| Self {
            surface: cx.focus_handle().tab_stop(false),
            region: cx.focus_handle().tab_stop(false),
            asked_at: None,
        });
        let (surface, region) = {
            let state = state.read(cx);
            (state.surface.clone(), state.region.clone())
        };
        if !offered && surface.contains_focused(window, cx) {
            region.focus(window, cx);
        }
        let region = region.is_focused(window).then_some(region);
        (state, region)
    }
}

/// A column with Astryx's 1px scroll sentinel above the "Load more" button,
/// under `rows` rows at least `min_width` wide, which `scroll` scrolls
/// sideways.
pub(super) fn load_more_surface(
    id: ElementId,
    state: &Entity<Loading>,
    rows: usize,
    min_width: f32,
    scroll: &ScrollHandle,
    loading: bool,
    on_load_more: LoadMoreHandler,
    cx: &App,
) -> FocusWithin {
    let t = cx.tokens();
    let sentinel = canvas(
        {
            let (state, on_load_more) = (state.clone(), on_load_more.clone());
            move |bounds, window, cx| {
                let in_view = window.content_mask().bounds.intersects(&bounds);
                if loading || !in_view || state.read(cx).asked_at == Some(rows) {
                    return;
                }
                state.update(cx, |state, _| state.asked_at = Some(rows));
                window.defer(cx, move |window, cx| {
                    on_load_more(&TableLoadTrigger::EndInView, window, cx);
                });
            }
        },
        |_, (), _, _| {},
    );
    let button = Button::new(id, i18n::translate(cx, "@astryx.table.loadMore", &[]))
        .loading(loading)
        .on_click(move |_, window, cx| {
            on_load_more(&TableLoadTrigger::Button, window, cx);
        });
    let surface = div()
        .flex()
        .flex_col()
        .items_center()
        .min_w(px(min_width))
        .py(px(t.space.s2))
        .gap(px(t.space.s2))
        .child(sentinel.flex_none().w_full().h(px(1.0)))
        .child(KeptInView {
            scroll: scroll.clone(),
            child: button.into_any_element(),
        });
    focus_within(&state.read(cx).surface, surface)
}

/// Moves `child` as little as it takes to stay between the side edges of the
/// area `scroll` scrolls, as CSS `position: sticky` with both inline insets
/// at 0. It adds no layout node.
struct KeptInView {
    scroll: ScrollHandle,
    child: AnyElement,
}

impl Element for KeptInView {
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
        (self.child.request_layout(window, cx), ())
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
        // The scroll area records its bounds before its content prepaints.
        let area = self.scroll.bounds();
        let last = (area.right() - bounds.size.width).max(area.left());
        let shift = if area.size.width > px(0.0) {
            bounds.left().clamp(area.left(), last) - bounds.left()
        } else {
            px(0.0)
        };
        window.with_element_offset(point(shift, px(0.0)), |window| {
            self.child.prepaint(window, cx);
        });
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
        self.child.paint(window, cx);
    }
}
