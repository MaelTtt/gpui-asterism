//! Astryx's `ContextMenu`: a menu that opens where the trigger area is
//! right-clicked.
//!
//! The menu is a [`DropdownMenu`]'s, rows, keys and all (Astryx reuses
//! `DropdownMenu`'s rendering and keyboard navigation the same way), placed
//! below a 1px box at the pointer inside the trigger, as Astryx's cursor
//! anchor: it follows the trigger as the content moves and flips at the
//! window's edges.

use std::{cell::Cell, rc::Rc, sync::Arc};

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, Bounds, ElementId, InteractiveElement, IntoElement, KeyBinding, MouseButton,
    MouseDownEvent, ParentElement, Pixels, Point, Position, Refineable as _, RenderOnce,
    SharedString, StyleRefinement, Styled, Window, actions,
    base::{POPUP_PRIORITY, layer_priority},
    canvas, deferred, point,
    prelude::FluentBuilder,
    px,
};

use crate::mirror::{div, is_rtl};

use super::{
    DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuDivider, DropdownMenuEntry,
    DropdownMenuGroup, DropdownMenuItem, DropdownMenuRadioGroup, DropdownMenuRadioItem,
    DropdownMenuSubMenu, ElementSize,
};
use crate::i18n::translate;

/// A [`ContextMenu`] row: Astryx exports `DropdownMenu`'s rows under
/// `ContextMenu` names.
pub type ContextMenuItem = DropdownMenuItem;
pub type ContextMenuDivider = DropdownMenuDivider;
pub type ContextMenuGroup = DropdownMenuGroup;
pub type ContextMenuCheckboxItem = DropdownMenuCheckboxItem;
pub type ContextMenuRadioGroup = DropdownMenuRadioGroup;
pub type ContextMenuRadioItem = DropdownMenuRadioItem;
pub type ContextMenuSubMenu = DropdownMenuSubMenu;

actions!(
    astryx_context_menu,
    [
        /// Opens a [`ContextMenu`] from the keyboard, at its trigger's
        /// bottom-start corner (Shift-F10 or the Menu key).
        OpenContextMenu
    ]
);

/// The trigger's key context, for [`OpenContextMenu`].
const CONTEXT: &str = "AsterismContextMenu";

/// The menu's least width (`minWidth: '160px'` in `ContextMenu.tsx`).
const MENU_WIDTH: f32 = 160.0;

/// Binds Shift-F10 and the Menu key, which open a context menu from the
/// keyboard as a browser's `contextmenu` event does.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("shift-f10", OpenContextMenu, Some(CONTEXT)),
        KeyBinding::new("menu", OpenContextMenu, Some(CONTEXT)),
    ]);
}

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type Condition = Rc<dyn Fn(&mut Window, &mut App) -> bool>;
type EntriesBuilder = Box<dyn FnOnce(&mut Window, &mut App) -> Vec<DropdownMenuEntry>>;

/// Astryx's context menu: right-click its children to open a menu of rows
/// below the pointer.
///
/// The first row takes focus as the menu opens (without a focus ring after
/// a right-click). The rows are [`DropdownMenu`]'s, with its keys: the
/// arrows, Home and End move between rows, typing jumps to a row, Enter or
/// Space chooses one, and Escape, Tab or a click outside close the menu,
/// giving focus back to what had it. Shift-F10 or the Menu key, with focus
/// inside the trigger, open it at the trigger's bottom-start corner.
///
/// ```no_run
/// # use gpui_asterism::*;
/// ContextMenu::new("file")
///     .item(ContextMenuItem::new("Rename"))
///     .item(ContextMenuDivider::new())
///     .item(ContextMenuItem::new("Delete").variant(DropdownMenuItemVariant::Destructive))
///     .child(Text::new("report-final.pdf"));
/// ```
#[derive(IntoElement)]
pub struct ContextMenu {
    id: ElementId,
    children: Vec<AnyElement>,
    entries: Vec<DropdownMenuEntry>,
    entries_on_open: Option<EntriesBuilder>,
    condition: Option<Condition>,
    from_keys: bool,
    menu_width: Option<Pixels>,
    size: ElementSize,
    label: Option<SharedString>,
    disabled: bool,
    on_open_change: Option<OpenChange>,
    style: StyleRefinement,
}

impl ContextMenu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            children: Vec::new(),
            entries: Vec::new(),
            entries_on_open: None,
            condition: None,
            from_keys: false,
            menu_width: None,
            size: ElementSize::Md,
            label: None,
            disabled: false,
            on_open_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// A row of the menu: an item, a divider, a group, checkbox or radio
    /// rows, or a sub-menu, as [`DropdownMenu::child`] takes.
    #[must_use]
    pub fn item(mut self, entry: impl Into<DropdownMenuEntry>) -> Self {
        self.entries.push(entry.into());
        self
    }

    #[must_use]
    pub fn items<E: Into<DropdownMenuEntry>>(
        mut self,
        entries: impl IntoIterator<Item = E>,
    ) -> Self {
        self.entries.extend(entries.into_iter().map(Into::into));
        self
    }

    /// Opens the menu only while `condition` holds, and leaves the click to a
    /// menu of the app's around it if there is one.
    pub(super) fn open_when(
        mut self,
        condition: impl Fn(&mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.condition = Some(Rc::new(condition));
        self
    }

    /// Whether a menu with a [condition](Self::open_when) opens from the
    /// keyboard too. The area then takes this menu's key context for its own.
    pub(super) fn opens_from_keys(mut self, opens: bool) -> Self {
        self.from_keys = opens;
        self
    }

    /// The rows, built only once the menu has opened.
    pub(super) fn items_on_open(
        mut self,
        build: impl FnOnce(&mut Window, &mut App) -> Vec<DropdownMenuEntry> + 'static,
    ) -> Self {
        self.entries_on_open = Some(Box::new(build));
        self
    }

    /// The menu's least width, 160 pixels by default.
    #[must_use]
    pub fn menu_width(mut self, width: impl Into<Pixels>) -> Self {
        self.menu_width = Some(width.into());
        self
    }

    /// The rows' size (medium by default).
    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = size;
        self
    }

    /// The menu's accessible name; Astryx's `@astryx.contextMenu.label`,
    /// "Context menu", by default.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Leaves right-clicks on the trigger alone.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called as the menu opens and closes, by reference so `cx.listener`
    /// fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for ContextMenu {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// Styles the trigger area (Astryx's `triggerXstyle`): a plain box hugging
/// its content by default; fill its parent to make all of it
/// right-clickable.
impl Styled for ContextMenu {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A context menu's state across frames.
#[derive(Default)]
struct MenuAt {
    open: Cell<bool>,
    /// The anchor's place in the trigger.
    point: Cell<Point<Pixels>>,
    /// How many times the menu opened: each open is a fresh menu, so a
    /// right-click while it is open opens it anew at the pointer, its first
    /// row focused, as Astryx's hide and show.
    opens: Cell<usize>,
    /// The trigger's bounds as last painted.
    bounds: Cell<Bounds<Pixels>>,
}

/// Keeps the 1px anchor inside the trigger along one axis: a point in the
/// trigger's last pixel steps back by that pixel (`keepAnchorInside` in
/// `ContextMenu.tsx`).
fn keep_inside(offset: f32, size: f32) -> f32 {
    if offset > size - 1.0 && offset <= size {
        (size - 1.0).max(0.0)
    } else {
        offset
    }
}

/// The 1px box the menu is placed below.
struct Anchor(StyleRefinement);

impl Styled for Anchor {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.0
    }
}

fn open_at(
    state: &MenuAt,
    local: Point<f32>,
    report: Option<&OpenChange>,
    window: &mut Window,
    cx: &mut App,
) {
    let size = state.bounds.get().size;
    state.point.set(point(
        px(keep_inside(local.x, f32::from(size.width))),
        px(keep_inside(local.y, f32::from(size.height))),
    ));
    state.opens.set(state.opens.get() + 1);
    state.open.set(true);
    if let Some(report) = report {
        report(&true, window, cx);
    }
    window.refresh();
}

/// What a [`ContextMenu`] of the app's is about to answer, for the menus the
/// components have of their own ([`ContextMenu::open_when`]).
#[derive(Default)]
struct Claimed {
    /// Where the button went down on it.
    press: Cell<Option<Point<Pixels>>>,
    /// Whether the keys now dispatched go through it.
    keys: Cell<bool>,
}

impl gpui::Global for Claimed {}

impl RenderOnce for ContextMenu {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let children = std::mem::take(&mut self.children);
        let style = std::mem::take(&mut self.style);
        self.on(div().children(children), window, cx)
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
    }
}

impl ContextMenu {
    /// Opens the menu, which has no children of its own, on `area`.
    pub(super) fn on<E>(self, area: E, window: &mut Window, cx: &mut App) -> E
    where
        E: InteractiveElement + ParentElement + Styled + FluentBuilder,
    {
        let id = self.id;
        let state = window
            .use_keyed_state(
                ElementId::NamedChild(Arc::new(id.clone()), "state".into()),
                cx,
                |_, _| Rc::new(MenuAt::default()),
            )
            .read(cx)
            .clone();
        let report = self.on_open_change;
        let opens = state.opens.get();
        let menu = (opens > 0).then(|| {
            let mut entries = self.entries;
            if let Some(build) = self.entries_on_open {
                entries.extend(build(window, cx));
            }
            let at = state.point.get();
            // The point counts from the trigger's left, as Astryx's `left`
            // does, and the anchor from where the trigger starts.
            let start = if is_rtl() {
                state.bounds.get().size.width - at.x - px(1.0)
            } else {
                at.x
            };
            let anchor = Anchor(StyleRefinement::default())
                .absolute()
                .left(start)
                .top(at.y)
                .w(px(1.0))
                .h(px(1.0))
                .0;
            let label = self
                .label
                .unwrap_or_else(|| translate(cx, "@astryx.contextMenu.label", &[]));
            let close = {
                let (state, report) = (state.clone(), report.clone());
                move |next: &bool, window: &mut Window, cx: &mut App| {
                    // Only a close: the menu opens from the trigger, and a
                    // menu an open has replaced no longer speaks for it.
                    if *next || state.opens.get() != opens || !state.open.get() {
                        return;
                    }
                    state.open.set(false);
                    if let Some(report) = &report {
                        report(&false, window, cx);
                    }
                    window.refresh();
                }
            };
            DropdownMenu::new(ElementId::NamedChild(
                Arc::new(id.clone()),
                format!("menu-{opens}").into(),
            ))
            .trigger(div().w(px(1.0)).h(px(1.0)))
            .anchored_at(anchor)
            .gap(0.0)
            .first_row_on_open(true)
            .theme_target(Component::ContextMenu, &[])
            .row_size(self.size)
            .menu_label(label)
            .menu_width(self.menu_width.unwrap_or(px(MENU_WIDTH)))
            .open(state.open.get())
            .on_open_change(close)
            .children(entries)
        });
        let measure = {
            let state = state.clone();
            canvas(
                move |bounds, _, _| state.bounds.set(bounds),
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        };
        let enabled = !self.disabled;
        let condition = self.condition;
        let claims = condition.is_none();
        // One an app has placed is an anchor already.
        area.map(|mut area| {
            area.style().position.get_or_insert(Position::Relative);
            area
        })
        .when(enabled && claims, |this| {
            this.capture_any_mouse_down(|event: &MouseDownEvent, _, cx| {
                if event.button == MouseButton::Right {
                    cx.default_global::<Claimed>()
                        .press
                        .set(Some(event.position));
                }
            })
            .capture_action(|_: &OpenContextMenu, _, cx| {
                cx.default_global::<Claimed>().keys.set(true);
            })
        })
        .when(enabled && (claims || self.from_keys), |this| {
            let (keys, keys_report) = (state.clone(), report.clone());
            let condition = condition.clone();
            this.key_context(CONTEXT)
                .on_action(move |_: &OpenContextMenu, window, cx| {
                    let claimed = cx.default_global::<Claimed>().keys.take();
                    if let Some(condition) = &condition
                        && (claimed || !condition(window, cx))
                    {
                        cx.propagate();
                        return;
                    }
                    // Pressed in the menu itself. A new one would give focus
                    // back to a row of this one, which is gone by then.
                    if keys.open.get() {
                        return;
                    }
                    let height = f32::from(keys.bounds.get().size.height);
                    open_at(&keys, point(0.0, height), keys_report.as_ref(), window, cx);
                })
        })
        .when(enabled, |this| {
            let (pointer, pointer_report) = (state.clone(), report.clone());
            this.on_mouse_down(
                MouseButton::Right,
                move |event: &MouseDownEvent, window, cx| {
                    if let Some(condition) = &condition {
                        let claimed = cx.default_global::<Claimed>().press.get();
                        if claimed == Some(event.position) || !condition(window, cx) {
                            return;
                        }
                    }
                    let origin = pointer.bounds.get().origin;
                    let local = event.position - origin;
                    open_at(
                        &pointer,
                        point(f32::from(local.x), f32::from(local.y)),
                        pointer_report.as_ref(),
                        window,
                        cx,
                    );
                    // The innermost context menu takes the click.
                    cx.stop_propagation();
                },
            )
        })
        .child(measure)
        // Popups of one priority stack as they nest: a layer deeper, the
        // menu is over a popup its children have open.
        .children(menu.map(|menu| deferred(menu).with_priority(layer_priority(POPUP_PRIORITY))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_menu_builder() {
        let menu = ContextMenu::new("menu")
            .item(ContextMenuItem::new("Copy"))
            .items([ContextMenuItem::new("Paste")])
            .menu_width(px(200.0))
            .size(ElementSize::Sm)
            .label("File actions")
            .disabled(true)
            .on_open_change(|_, _, _| {})
            .child("Right-click here");
        assert_eq!(menu.entries.len(), 2);
        assert_eq!(menu.children.len(), 1);
        assert_eq!(menu.menu_width, Some(px(200.0)));
        assert_eq!(menu.size, ElementSize::Sm);
        assert_eq!(menu.label.as_deref(), Some("File actions"));
        assert!(menu.disabled && menu.on_open_change.is_some());

        let menu = ContextMenu::new("menu");
        assert_eq!(
            (menu.size, menu.menu_width, menu.disabled),
            (ElementSize::Md, None, false)
        );
    }

    #[test]
    fn the_anchor_stays_inside_the_trigger() {
        assert_eq!(keep_inside(10.0, 100.0), 10.0);
        assert_eq!(keep_inside(100.0, 100.0), 99.0);
        assert_eq!(keep_inside(99.5, 100.0), 99.0);
        assert_eq!(keep_inside(99.0, 100.0), 99.0);
        assert_eq!(keep_inside(120.0, 100.0), 120.0);
        assert_eq!(keep_inside(0.0, 0.0), 0.0);
    }
}
