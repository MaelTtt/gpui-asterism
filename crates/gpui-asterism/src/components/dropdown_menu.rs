//! Astryx's `DropdownMenu`: a button that opens a menu of actions, toggles
//! and choices.
//!
//! `gpui-base` has no menu primitive. Its `Popover` hosts the menu (layer,
//! Escape, a click outside, focus given back to the trigger) and its
//! `Button` is each row (pointer, Enter and Space, the row's role); this
//! module adds what Astryx's `useInternalListFocus` adds on the web: arrow
//! keys, Home, End and typeahead moving focus between rows, and focus
//! following the pointer.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use asterism_tokens::{Component, Property, Tokens};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, DispatchPhase, ElementId, FocusHandle, FontWeight,
    InteractiveElement as _, IntoElement, KeyBinding, KeyDownEvent, MouseButton, MouseClickEvent,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, NoAction, ParentElement as _, Pixels, Point,
    Refineable as _, RenderOnce, Role, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Task, Window,
    accesskit::HasPopup,
    base::{
        CheckboxState, DeferredPopover, FocusTrapElement as _, GlobalState, LayoutDirection, Popup,
        actions::{
            Cancel, Confirm, SelectDown, SelectFirst, SelectLast, SelectLeft, SelectPageDown,
            SelectPageUp, SelectRight, SelectUp,
        },
    },
    canvas,
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{self, Div, div};

use super::{
    Button, ControlSize, Divider, ElementSize, PopoverAlignment, PopoverPlacement, Spinner,
    SpinnerSize, checkbox, drop_shadows,
    focus::{ControlFocus, hover_group},
    href::{MiddleClick as _, open_href},
    icon::{Glyph, IconSlot, current_color_icon},
    modal::WindowEscape,
    padding_box,
    popover::{Placed, PopupTrigger, anchor, place, refuse_press, toward},
    radio,
    scroll_chain::{ContainScroll as _, scroll_handle},
    tooltip::entrance,
    type_to_select::{TypeToSelect, printable_char},
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    aria::Aria as _,
    components::{AstryxValue as _, astryx_values},
    fade::{self, Fade},
    i18n::translate,
    scope::{scope, scoped_tokens},
    styled::LayerText as _,
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// The menu's height cap without [`DropdownMenu::menu_max_height`]
/// (`maxBlockSize: min(300px, …)` in `DropdownMenu.tsx`); a flyout's cap.
const MAX_HEIGHT: f32 = 300.0;

/// A flyout's least width (`min(160px, …)` in `DropdownMenuSubMenu.tsx`).
const FLYOUT_MIN_WIDTH: f32 = 160.0;

/// How soon after a hovering pointer opens a flyout a click on its row
/// keeps it open rather than closing it (`useMenuHover.ts`).
pub(super) const CLICK_GUARD: Duration = Duration::from_millis(500);

/// How long the press that opens a menu lasts before letting go picks a row,
/// unless the pointer has been over the menu (`MENU_PRESS_SETTLE_MS`).
const PRESS_SETTLE: Duration = Duration::from_millis(300);

/// How long after a flyout closes a pointer entering its row is ignored
/// (`useMenuHover.ts`).
pub(super) const REOPEN_SUPPRESS: Duration = Duration::from_millis(300);

/// The menu's key context, under `gpui-base`'s `PopoverContent`.
const CONTEXT: &str = "DropdownMenu";

/// The menu's key context with a header or footer, where Tab walks them.
const REGIONS_CONTEXT: &str = "DropdownMenu regions";

/// A flyout's key context.
const FLYOUT_CONTEXT: &str = "DropdownMenuFlyout";

/// Binds the menu's keys to `gpui-base`'s actions, so an app's keymap can
/// rebind them: the arrows, Home and End move between rows, Right opens a
/// sub-menu and Left closes it. Tab and Shift-Tab are taken from the
/// window's focus cycle, so the menu closes on them as on the web instead
/// of letting focus out of the open menu; with a header or footer the
/// window's cycle walks the menu's regions.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectUp, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(CONTEXT)),
        KeyBinding::new("pageup", SelectPageUp, Some(CONTEXT)),
        KeyBinding::new("pagedown", SelectPageDown, Some(CONTEXT)),
        KeyBinding::new("left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(CONTEXT)),
        KeyBinding::new("tab", NoAction, Some("DropdownMenu && !regions")),
        KeyBinding::new("shift-tab", NoAction, Some("DropdownMenu && !regions")),
        KeyBinding::new("tab", NoAction, Some(FLYOUT_CONTEXT)),
        KeyBinding::new("shift-tab", NoAction, Some(FLYOUT_CONTEXT)),
    ]);
}

/// A [`DropdownMenuItem`]'s emphasis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DropdownMenuItemVariant {
    #[default]
    Default,
    /// An irreversible action: error-colored text.
    Destructive,
}

astryx_values!(DropdownMenuItemVariant { Default => "default", Destructive => "destructive" });

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type HoverHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type Notify = Rc<dyn Fn(&mut Window, &mut App)>;
type SelectHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// A row that runs an action.
pub struct DropdownMenuItem {
    label: SharedString,
    description: Option<SharedString>,
    icon: Option<IconSlot>,
    end_content: Option<AnyElement>,
    on_click: Option<ClickHandler>,
    href: Option<SharedString>,
    disabled: bool,
    variant: DropdownMenuItemVariant,
    close_on_select: bool,
}

impl DropdownMenuItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            description: None,
            icon: None,
            end_content: None,
            on_click: None,
            href: None,
            disabled: false,
            variant: DropdownMenuItemVariant::default(),
            close_on_select: true,
        }
    }

    /// A second line in supporting type.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Drawn before the label in a 1rem box, in the secondary text color
    /// (the error color for a destructive row).
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(IconSlot::element(icon));
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn icon_named(mut self, name: &str) -> Self {
        self.icon = IconSlot::named(name);
        self
    }

    /// Drawn at the row's end, such as a [`Kbd`](super::Kbd) shortcut.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Makes the row a link that opens with the platform, after
    /// [`on_click`](Self::on_click). A middle click, or one with a modifier
    /// held, only opens it.
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: DropdownMenuItemVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Whether choosing the row closes the menu (on by default).
    #[must_use]
    pub fn close_on_select(mut self, close: bool) -> Self {
        self.close_on_select = close;
        self
    }
}

/// A row that toggles a setting, with a checkbox. Controlled:
/// [`on_change`](Self::on_change) reports the next value.
pub struct DropdownMenuCheckboxItem {
    label: SharedString,
    description: Option<SharedString>,
    icon: Option<IconSlot>,
    end_content: Option<AnyElement>,
    checked: bool,
    on_change: Option<OpenChange>,
    disabled: bool,
    close_on_select: bool,
}

impl DropdownMenuCheckboxItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            description: None,
            icon: None,
            end_content: None,
            checked: false,
            on_change: None,
            disabled: false,
            close_on_select: false,
        }
    }

    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Called with the value the user asks for, by reference so
    /// `cx.listener` fits.
    #[must_use]
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(IconSlot::element(icon));
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn icon_named(mut self, name: &str) -> Self {
        self.icon = IconSlot::named(name);
        self
    }

    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether toggling closes the menu (off by default, so several
    /// settings can change at once).
    #[must_use]
    pub fn close_on_select(mut self, close: bool) -> Self {
        self.close_on_select = close;
        self
    }
}

/// One choice of a [`DropdownMenuRadioGroup`].
pub struct DropdownMenuRadioItem {
    value: SharedString,
    label: SharedString,
    description: Option<SharedString>,
    icon: Option<IconSlot>,
    end_content: Option<AnyElement>,
    disabled: bool,
}

impl DropdownMenuRadioItem {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: None,
            icon: None,
            end_content: None,
            disabled: false,
        }
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(IconSlot::element(icon));
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn icon_named(mut self, name: &str) -> Self {
        self.icon = IconSlot::named(name);
        self
    }

    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Rows choosing one value, each with a radio. Controlled:
/// [`on_change`](Self::on_change) reports the chosen value.
pub struct DropdownMenuRadioGroup {
    label: SharedString,
    value: Option<SharedString>,
    on_change: Option<SelectHandler>,
    close_on_select: bool,
    items: Vec<DropdownMenuRadioItem>,
}

impl DropdownMenuRadioGroup {
    /// `label` names the group for assistive technology.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: None,
            on_change: None,
            close_on_select: true,
            items: Vec::new(),
        }
    }

    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Whether choosing closes the menu (on by default).
    #[must_use]
    pub fn close_on_select(mut self, close: bool) -> Self {
        self.close_on_select = close;
        self
    }

    #[must_use]
    pub fn child(mut self, item: DropdownMenuRadioItem) -> Self {
        self.items.push(item);
        self
    }

    #[must_use]
    pub fn children(mut self, items: impl IntoIterator<Item = DropdownMenuRadioItem>) -> Self {
        self.items.extend(items);
        self
    }
}

/// Rows under an optional heading, which names the group.
#[derive(Default)]
pub struct DropdownMenuGroup {
    title: Option<SharedString>,
    entries: Vec<DropdownMenuEntry>,
}

impl DropdownMenuGroup {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into()).filter(|title: &SharedString| !title.is_empty());
        self
    }

    #[must_use]
    pub fn child(mut self, entry: impl Into<DropdownMenuEntry>) -> Self {
        self.entries.push(entry.into());
        self
    }

    #[must_use]
    pub fn children<E: Into<DropdownMenuEntry>>(
        mut self,
        entries: impl IntoIterator<Item = E>,
    ) -> Self {
        self.entries.extend(entries.into_iter().map(Into::into));
        self
    }
}

/// A rule between rows.
#[derive(Clone, Copy, Debug, Default)]
pub struct DropdownMenuDivider;

impl DropdownMenuDivider {
    pub fn new() -> Self {
        Self
    }
}

/// How a [`DropdownMenuSubMenu`] shows its rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DropdownMenuSubMenuPresentation {
    /// Beside its row, in a menu of their own.
    Flyout,
    /// In place of the menu's rows, after a Back row.
    DrillIn,
    /// Astryx drills in when a finger opened the menu and flies out
    /// otherwise. GPUI reports no coarse pointer, so this flies out.
    #[default]
    Adaptive,
}

astryx_values!(DropdownMenuSubMenuPresentation {
    Flyout => "flyout",
    DrillIn => "drill-in",
    Adaptive => "adaptive",
});

/// A row that opens a nested menu of its own rows: beside it (a flyout), or
/// in place of the menu's rows after a Back row (drill-in).
///
/// A hovering pointer opens the flyout after [`delay`](Self::delay), and it
/// closes [`hide_delay`](Self::hide_delay) after the pointer leaves both;
/// a click, Enter, Space or Right opens it with focus on its first row, and
/// Left or Escape close it, giving focus back to the row. Choosing a row in
/// it closes the whole menu.
pub struct DropdownMenuSubMenu {
    label: SharedString,
    description: Option<SharedString>,
    icon: Option<IconSlot>,
    disabled: bool,
    has_spinner: bool,
    menu_width: Option<Pixels>,
    on_open_change: Option<OpenChange>,
    presentation: DropdownMenuSubMenuPresentation,
    delay: Duration,
    hide_delay: Duration,
    header: Option<AnyElement>,
    footer: Option<AnyElement>,
    entries: Vec<DropdownMenuEntry>,
}

impl DropdownMenuSubMenu {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            description: None,
            icon: None,
            disabled: false,
            has_spinner: false,
            menu_width: None,
            on_open_change: None,
            presentation: DropdownMenuSubMenuPresentation::default(),
            delay: Duration::from_millis(150),
            hide_delay: Duration::from_millis(200),
            header: None,
            footer: None,
            entries: Vec::new(),
        }
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(IconSlot::element(icon));
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn icon_named(mut self, name: &str) -> Self {
        self.icon = IconSlot::named(name);
        self
    }

    /// A disabled row shows but never opens.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A spinner in place of the chevron, while the rows load.
    #[must_use]
    pub fn has_spinner(mut self, has_spinner: bool) -> Self {
        self.has_spinner = has_spinner;
        self
    }

    /// The flyout's least width (160px by default); it grows to fit its
    /// rows and stays inside the window.
    #[must_use]
    pub fn menu_width(mut self, width: impl Into<Pixels>) -> Self {
        self.menu_width = Some(width.into());
        self
    }

    /// Called as the nested menu opens and closes.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn presentation(mut self, presentation: DropdownMenuSubMenuPresentation) -> Self {
        self.presentation = presentation;
        self
    }

    /// How long a hovering pointer waits before the flyout opens (150ms by
    /// default). Keys never wait.
    #[must_use]
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// How long the flyout stays open after the pointer leaves (200ms by
    /// default).
    #[must_use]
    pub fn hide_delay(mut self, delay: Duration) -> Self {
        self.hide_delay = delay;
        self
    }

    /// Content above the nested rows, beside them rather than among them.
    /// With a header or footer, Tab and Shift-Tab walk the header's
    /// controls, the rows as one stop and the footer's controls, wrapping,
    /// and a pointer leaving the flyout does not close it while focus is in
    /// it.
    #[must_use]
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }

    /// Content below the nested rows. See [`header`](Self::header).
    #[must_use]
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    #[must_use]
    pub fn child(mut self, entry: impl Into<DropdownMenuEntry>) -> Self {
        self.entries.push(entry.into());
        self
    }

    #[must_use]
    pub fn children<E: Into<DropdownMenuEntry>>(
        mut self,
        entries: impl IntoIterator<Item = E>,
    ) -> Self {
        self.entries.extend(entries.into_iter().map(Into::into));
        self
    }
}
// Rows are data a menu reads, not elements; they chain as elements do.
impl gpui::prelude::FluentBuilder for DropdownMenuItem {}
impl gpui::prelude::FluentBuilder for DropdownMenuCheckboxItem {}
impl gpui::prelude::FluentBuilder for DropdownMenuRadioItem {}
impl gpui::prelude::FluentBuilder for DropdownMenuRadioGroup {}
impl gpui::prelude::FluentBuilder for DropdownMenuGroup {}
impl gpui::prelude::FluentBuilder for DropdownMenuSubMenu {}

/// Anything a [`DropdownMenu`] or a [`DropdownMenuGroup`] holds.
pub enum DropdownMenuEntry {
    Item(DropdownMenuItem),
    Checkbox(DropdownMenuCheckboxItem),
    Radio(DropdownMenuRadioGroup),
    Group(DropdownMenuGroup),
    SubMenu(DropdownMenuSubMenu),
    Divider,
}

impl From<DropdownMenuSubMenu> for DropdownMenuEntry {
    fn from(sub: DropdownMenuSubMenu) -> Self {
        Self::SubMenu(sub)
    }
}

impl From<DropdownMenuItem> for DropdownMenuEntry {
    fn from(item: DropdownMenuItem) -> Self {
        Self::Item(item)
    }
}

impl From<DropdownMenuCheckboxItem> for DropdownMenuEntry {
    fn from(item: DropdownMenuCheckboxItem) -> Self {
        Self::Checkbox(item)
    }
}

impl From<DropdownMenuRadioGroup> for DropdownMenuEntry {
    fn from(group: DropdownMenuRadioGroup) -> Self {
        Self::Radio(group)
    }
}

impl From<DropdownMenuGroup> for DropdownMenuEntry {
    fn from(group: DropdownMenuGroup) -> Self {
        Self::Group(group)
    }
}

impl From<DropdownMenuDivider> for DropdownMenuEntry {
    fn from(_: DropdownMenuDivider) -> Self {
        Self::Divider
    }
}

/// Astryx's dropdown menu: a [`Button`] with a chevron that opens a menu
/// of rows below it.
///
/// Clicking the button, or Enter, Space or Down on it, opens the menu; Up
/// opens it on the last row. In the menu, the arrow keys, Home and End
/// move between rows (wrapping), typing jumps to the next row starting
/// with what was typed, Enter or Space chooses a row, and Escape, Tab or a
/// click outside close it, giving focus back to the button. Rows follow
/// the pointer as the keyboard does. The menu is uncontrolled unless
/// [`open`](Self::open) is set.
///
/// ```no_run
/// # use gpui_asterism::*;
/// DropdownMenu::new("actions")
///     .button(Button::new("actions-button", "Actions"))
///     .child(DropdownMenuItem::new("Edit").on_click(|_, _, _| println!("edit")))
///     .child(DropdownMenuDivider::new())
///     .child(
///         DropdownMenuItem::new("Delete").variant(DropdownMenuItemVariant::Destructive),
///     );
/// ```
#[derive(IntoElement)]
pub struct DropdownMenu {
    id: ElementId,
    button: Option<Button>,
    trigger: Option<PopupTrigger>,
    has_chevron: bool,
    open: Option<bool>,
    on_open_change: Option<OpenChange>,
    menu_width: Option<Pixels>,
    menu_max_height: Option<Pixels>,
    placement: PopoverPlacement,
    alignment: PopoverAlignment,
    header: Option<AnyElement>,
    footer: Option<AnyElement>,
    on_click: Option<Rc<dyn Fn(&bool, &mut Window, &mut App)>>,
    entries: Vec<DropdownMenuEntry>,
    row_size: Option<ElementSize>,
    menu_label: Option<SharedString>,
    /// See [`anchored_at`](Self::anchored_at).
    anchor_style: Option<StyleRefinement>,
    /// See [`gap`](Self::gap).
    gap: Option<f32>,
    /// See [`first_row_on_open`](Self::first_row_on_open).
    opens_on: Option<Edge>,
    /// The theme target recoloring the menu's text, with its props.
    theme: (Component, &'static [(&'static str, &'static str)]),
}
impl DropdownMenu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            button: None,
            trigger: None,
            has_chevron: true,
            open: None,
            on_open_change: None,
            menu_width: None,
            menu_max_height: None,
            placement: PopoverPlacement::default(),
            alignment: PopoverAlignment::default(),
            header: None,
            footer: None,
            on_click: None,
            entries: Vec::new(),
            row_size: None,
            menu_label: None,
            anchor_style: None,
            gap: None,
            opens_on: None,
            theme: (Component::DropdownMenu, &[("presentation", "popover")]),
        }
    }

    /// The button that opens the menu; its label names the menu and its
    /// size sizes the rows. Without one, a secondary button labeled with
    /// Astryx's `@astryx.dropdownMenu.label`, "Menu".
    #[must_use]
    pub fn button(mut self, button: Button) -> Self {
        self.button = Some(button);
        self
    }

    /// Any element in place of the button, drawn as is (Astryx's
    /// `renderTrigger`): clicking it, or Enter, Space or Down while it has
    /// focus, opens the menu.
    #[must_use]
    pub fn trigger(mut self, trigger: impl IntoElement + 'static) -> Self {
        self.trigger = Some(PopupTrigger::new(trigger));
        self
    }

    /// Whether the button ends with a chevron (on by default; never on an
    /// icon-only button).
    #[must_use]
    pub fn has_chevron(mut self, has_chevron: bool) -> Self {
        self.has_chevron = has_chevron;
        self
    }

    /// Shows the menu while `open`, whatever the user does; report their
    /// requests with [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Called with the open state the user asks for, by reference so
    /// `cx.listener` fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// The menu's least width. Without it the menu is at least as wide as
    /// its trigger. Either way it grows to fit its rows and keeps the
    /// spacing scale's step 4 from each window edge.
    #[must_use]
    pub fn menu_width(mut self, width: impl Into<Pixels>) -> Self {
        self.menu_width = Some(width.into());
        self
    }

    /// The menu's greatest height (300px by default); taller menus scroll.
    #[must_use]
    pub fn menu_max_height(mut self, height: impl Into<Pixels>) -> Self {
        self.menu_max_height = Some(height.into());
        self
    }

    #[must_use]
    pub fn placement(mut self, placement: PopoverPlacement) -> Self {
        self.placement = placement;
        self
    }

    #[must_use]
    pub fn alignment(mut self, alignment: PopoverAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Content above the rows, beside the menu rather than in it: a field
    /// that filters them, say. With a header or footer, Tab and Shift-Tab
    /// walk the header's controls, the rows as one stop and the footer's
    /// controls, wrapping, instead of closing the menu.
    #[must_use]
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }

    /// Content below the rows. See [`header`](Self::header).
    #[must_use]
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    /// Called on each press of the trigger (or Enter or Space on it), with
    /// whether it opens the menu or closes it.
    #[must_use]
    pub fn on_click(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
    #[must_use]
    pub fn child(mut self, entry: impl Into<DropdownMenuEntry>) -> Self {
        self.entries.push(entry.into());
        self
    }

    #[must_use]
    pub fn children<E: Into<DropdownMenuEntry>>(
        mut self,
        entries: impl IntoIterator<Item = E>,
    ) -> Self {
        self.entries.extend(entries.into_iter().map(Into::into));
        self
    }

    /// The rows' size where a custom trigger has no button to take it
    /// from (Astryx's `DropdownMenuContext` `menuSize`).
    #[must_use]
    pub(crate) fn row_size(mut self, size: ElementSize) -> Self {
        self.row_size = Some(size);
        self
    }

    /// The menu's accessible name where a custom trigger has no button
    /// label to name it.
    #[must_use]
    pub(crate) fn menu_label(mut self, label: impl Into<SharedString>) -> Self {
        self.menu_label = Some(label.into());
        self
    }

    /// Styles the box the menu is placed from, in place of the trigger's
    /// own: a 1px box at a point for `ContextMenu`.
    #[must_use]
    pub(crate) fn anchored_at(mut self, style: StyleRefinement) -> Self {
        self.anchor_style = Some(style);
        self
    }

    /// The room between the trigger and the menu (`--spacing-1` by
    /// default).
    #[must_use]
    pub(crate) fn gap(mut self, gap: f32) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Whether a menu its owner opens lands on its first row or on the menu
    /// itself, where the way it opened otherwise tells: a press on the
    /// trigger leaves focus on the menu.
    #[must_use]
    pub(crate) fn first_row_on_open(mut self, first: bool) -> Self {
        self.opens_on = Some(if first { Edge::First } else { Edge::Menu });
        self
    }

    /// The theme target that recolors the menu's text, and its props.
    #[must_use]
    pub(crate) fn theme_target(
        mut self,
        component: Component,
        props: &'static [(&'static str, &'static str)],
    ) -> Self {
        self.theme = (component, props);
        self
    }
}

/// Where focus lands as the menu opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    First,
    Last,
    /// The menu itself, so no row looks chosen.
    Menu,
}

/// Where focus lands as a drilled-in view shows: on its first row after
/// Back for a keyboard open, on the menu itself for a pointer's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewFocus {
    First,
    Menu,
}

#[derive(Default)]
struct MenuState {
    /// Whether the menu showed in the last frame, to catch it opening.
    shown: Cell<bool>,
    /// Set by the key or the press that opens the menu; without either, an
    /// app opened it.
    pending: Cell<Option<Edge>>,
    drawn: Cell<bool>,
    /// Whether the menu was already open when it was first drawn, which
    /// moves no focus.
    came_open: Cell<bool>,
    /// The trigger Down went into the open menu from, which gets focus back:
    /// `gpui-base` only knows what had it as the menu opened.
    entered_from: RefCell<Option<FocusHandle>>,
    /// Closes a menu that `came_open` while focus is still outside it.
    escape: WindowEscape,
    /// Set by a Tab that closes the menu: whether focus then goes back from
    /// the trigger (Shift) or on.
    leaving: Cell<Option<bool>>,
    /// The shown rows and the menu's own focus, for Down on the trigger.
    rows: RefCell<Option<(Rc<Vec<RowStop>>, FocusHandle)>>,
    typed: TypeToSelect,
    /// Whether the menu was open in the last render, to catch it closing.
    was_open: Cell<bool>,
    /// Set by a press, Enter or Space on the trigger, for
    /// [`DropdownMenu::on_click`].
    clicked: Cell<bool>,
    /// The open sub-menus.
    subs: RefCell<SubMenus>,
    /// A flyout level whose first row takes focus once it renders.
    focus_first: Cell<Option<usize>>,
    /// Where focus lands once a drilled-in view shows.
    view_focus: Cell<Option<ViewFocus>>,
    /// A row that takes focus back once it renders again (a popped view's).
    focus_row: RefCell<Option<ElementId>>,
    /// Each shown surface's bounds as last painted: the menu's, then each
    /// open flyout's.
    surfaces: RefCell<Vec<Bounds<Pixels>>>,
    /// The press the menu opened under, until its button is let go.
    held: Cell<Option<Held>>,
    /// Set while that button's release is dispatched, for the row under it.
    releasing: Cell<bool>,
}

/// A press a menu opened under, on its trigger or for a context menu.
#[derive(Clone, Copy)]
struct Held {
    since: Instant,
    /// Whether the pointer has been over the menu since.
    entered: bool,
}

impl MenuState {
    /// Follows the button the menu opened under, as a native menu does: let
    /// go over a row, it picks the row; outside the menu and its trigger, it
    /// closes the menu. A short press that never reached the menu, a click,
    /// leaves it open (`menuPressTransition` in `menuPressGesture.ts`).
    fn follow_press(self: &Rc<Self>, placed: Placed, request: OpenChange, window: &mut Window) {
        if self.held.get().is_none() {
            return;
        }
        let state = self.clone();
        window.on_mouse_event(move |_: &MouseDownEvent, phase, _, _| {
            if phase == DispatchPhase::Capture {
                state.held.set(None);
            }
        });
        let state = self.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, _| {
            if phase != DispatchPhase::Capture {
                return;
            }
            if event.pressed_button.is_none() {
                state.held.set(None);
            } else if let Some(held) = state.held.get()
                && state.over_surfaces(0, event.position)
            {
                state.held.set(Some(Held {
                    entered: true,
                    ..held
                }));
            }
        });
        let state = self.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture {
                return;
            }
            let Some(held) = state.held.take() else {
                return;
            };
            let pressed_for = cx
                .background_executor()
                .now()
                .saturating_duration_since(held.since);
            if !held.entered && pressed_for < PRESS_SETTLE {
                return;
            }
            if state.over_surfaces(0, event.position) {
                state.releasing.set(true);
                let state = state.clone();
                window.defer(cx, move |_, _| state.releasing.set(false));
            } else if !placed.over_trigger(event.position, cx) {
                request(&false, window, cx);
            }
        });
    }

    /// Whether `point` is over a shown surface, from the `from`th on.
    fn over_surfaces(&self, from: usize, point: Point<Pixels>) -> bool {
        let shown = self.subs.borrow().flyouts.len();
        self.surfaces
            .borrow()
            .iter()
            .enumerate()
            .any(|(i, bounds)| i >= from && i <= shown && bounds.contains(&point))
    }
}

/// The sub-menus open in a menu.
#[derive(Default)]
struct SubMenus {
    /// Drilled-in views, outermost first.
    views: Vec<Drill>,
    /// Open flyouts, the one opened from the shown rows first.
    flyouts: Vec<Flyout>,
    /// Hover-intent timers, by the level whose flyout they open or close.
    timers: Vec<Option<Task<()>>>,
    /// The flyout last closed (its level and place there) and when.
    closed: Option<(usize, usize, Instant)>,
}

impl SubMenus {
    /// Which sub-menu of level `depth` has its flyout open.
    fn open_at(&self, depth: usize) -> Option<usize> {
        self.flyouts.get(depth).map(|flyout| flyout.ordinal)
    }

    fn cancel(&mut self, depth: usize) {
        if let Some(timer) = self.timers.get_mut(depth) {
            *timer = None;
        }
    }

    fn cancel_through(&mut self, depth: usize) {
        for timer in self.timers.iter_mut().take(depth + 1) {
            *timer = None;
        }
    }
}

/// A drilled-in view: which sub-menu of the level shown before it.
struct Drill {
    ordinal: usize,
    /// Its row, which takes focus back as the view closes.
    row: ElementId,
    on_open_change: Option<OpenChange>,
}

struct Flyout {
    /// Which sub-menu of its level.
    ordinal: usize,
    /// When a hovering pointer opened it, until a click confirms it.
    hovered_at: Option<Instant>,
    row: FocusHandle,
    /// Its frame with a header or footer, which keeps it open while it
    /// holds focus.
    frame: Option<FocusHandle>,
    on_open_change: Option<OpenChange>,
    /// Registers the flyout as a popup opened from inside the menu's
    /// popover, so a press in it is not a press outside the menu.
    _layer: DeferredPopover,
}

/// A focusable row, for keyboard navigation.
pub(super) struct RowStop {
    pub(super) focus: FocusHandle,
    /// Its text, for typeahead.
    pub(super) label: SharedString,
    /// The keys reach a disabled row, but no menu opens on it.
    disabled: bool,
    /// Where it was last drawn, for paging.
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl RowStop {
    pub(super) fn new(focus: FocusHandle, label: SharedString) -> Self {
        Self {
            focus,
            label,
            disabled: false,
            bounds: Rc::default(),
        }
    }
}

/// The row a menu opens on: its first enabled one, or its last.
fn landing(stops: &[RowStop], edge: Edge) -> Option<FocusHandle> {
    let mut enabled = stops.iter().filter(|stop| !stop.disabled);
    match edge {
        Edge::First => enabled.next(),
        Edge::Last => enabled.next_back(),
        Edge::Menu => None,
    }
    .map(|stop| stop.focus.clone())
}

impl RenderOnce for DropdownMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let named = |name: &str| ElementId::NamedChild(Arc::new(id.clone()), name.into());
        let internal = window.use_keyed_state(named("open"), cx, |_, _| false);
        let open = self.open.unwrap_or(*internal.read(cx));
        let state = window
            .use_keyed_state(named("state"), cx, |_, _| Rc::new(MenuState::default()))
            .read(cx)
            .clone();
        let was_open = state.was_open.replace(open);
        let leaving = state.leaving.take();
        if !open {
            state.pending.set(None);
            state.came_open.set(false);
            state.escape.release();
            let entered = state.entered_from.take();
            let rows = state.rows.take();
            // An Escape has already taken focus out of the menu, to nowhere.
            let entered = entered.filter(|_| {
                window.focused(cx).is_none()
                    || rows.is_some_and(|(_, menu)| menu.contains_focused(window, cx))
            });
            if was_open {
                close_all(&state, window, cx);
            }
            if entered.is_some() || (was_open && leaving.is_some()) {
                // After `gpui-base` has given focus back, which it does once
                // this frame is drawn.
                window.defer(cx, move |window, cx| {
                    window.defer(cx, move |window, cx| {
                        if let Some(trigger) = entered {
                            window.focus(&trigger, cx);
                        }
                        if let Some(back) = leaving {
                            move_on(back, window, cx);
                        }
                    });
                });
            }
        }
        let stays_out = !state.drawn.replace(true) && open && self.opens_on.is_none();
        let out = stays_out.then(|| keyed_focus(named("out"), window, cx));
        if let Some(out) = &out {
            state.came_open.set(true);
            // `gpui-base` focuses what it opens once this frame is drawn.
            let out = out.clone();
            window.defer(cx, move |window, cx| {
                let before = window.focused(cx);
                window.defer(cx, move |window, cx| {
                    if !out.is_focused(window) {
                        return;
                    }
                    match before {
                        Some(before) => window.focus(&before, cx),
                        None => window.blur(cx),
                    }
                });
            });
        }
        let user = self.on_open_change;
        let request: OpenChange = Rc::new(move |next: &bool, window, cx| {
            internal.update(cx, |open, _| *open = *next);
            if let Some(user) = &user {
                user(next, window, cx);
            }
            window.refresh();
        });

        let size = self.row_size.unwrap_or_else(|| {
            self.button
                .as_ref()
                .map_or(ElementSize::Md, Button::element_size)
        });
        let label = match self.menu_label {
            Some(label) => label,
            None => self.button.as_ref().map_or_else(
                || translate(cx, "@astryx.dropdownMenu.label", &[]),
                |button| button.label().clone(),
            ),
        };
        let popup = if self.header.is_some() || self.footer.is_some() {
            HasPopup::Dialog
        } else {
            HasPopup::Menu
        };
        let refuses = match (&self.trigger, &self.button) {
            (Some(trigger), _) => trigger.refuses_press(),
            (None, Some(button)) => button.refuses_press(),
            (None, None) => false,
        };
        let shrinks = match (&self.trigger, &self.button) {
            (Some(trigger), _) => trigger.shrinks(),
            (None, Some(button)) => !button.is_icon_only(),
            (None, None) => true,
        };
        let trigger = match self.trigger {
            Some(trigger) => trigger.element(popup, open),
            None => {
                let button = self
                    .button
                    .unwrap_or_else(|| Button::new(named("button"), label.clone()));
                let chevron = self.has_chevron && !button.is_icon_only();
                let icons = &cx.theme().astryx().icons;
                let rem = f32::from(window.rem_size());
                button
                    .selected(open)
                    .opens(popup, open)
                    .when(chevron, |button| {
                        button.child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size(px(rem))
                                .child(current_color_icon(Glyph::ChevronDown.of(icons), rem, 0.0)),
                        )
                    })
                    .into_any_element()
            }
        };

        let gap = self.gap.unwrap_or(cx.tokens().space.s1);
        let placed = place(&id, self.placement, self.alignment, gap, window, cx);
        // The trigger's width from the last frame, the menu's least width.
        let min_width = placed.trigger_width(cx);
        let (measure_trigger, measure_layer) = (placed.clone(), placed.clone());
        if !open {
            entrance(id.clone(), false, gap, window, cx);
        }
        let toward = toward(placed.side, cx);
        let keys = {
            let (state, request) = (state.clone(), request.clone());
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let keystroke = &event.keystroke;
                if event.is_held || keystroke.modifiers.modified() {
                    return;
                }
                match keystroke.key.as_str() {
                    "down" | "up" if !open => {
                        let edge = if keystroke.key == "down" {
                            Edge::First
                        } else {
                            Edge::Last
                        };
                        state.pending.set(Some(edge));
                        request(&true, window, cx);
                        cx.stop_propagation();
                    }
                    // Open with focus still on the trigger: in to the rows.
                    "down" => {
                        let target = state.rows.borrow().as_ref().map(|(stops, menu)| {
                            landing(stops, Edge::First).unwrap_or_else(|| menu.clone())
                        });
                        if let Some(target) = target {
                            *state.entered_from.borrow_mut() = window.focused(cx);
                            window.focus(&target, cx);
                            cx.stop_propagation();
                        }
                    }
                    _ => {}
                }
            }
        };
        // Enter and Space reach `gpui-base`'s trigger as `Confirm`, which
        // runs before key listeners; this sees it first, on the way down.
        let confirm = {
            let state = state.clone();
            move |_: &Confirm, _: &mut Window, _: &mut App| {
                state.pending.set(Some(Edge::First));
                state.clicked.set(true);
            }
        };
        let pointer = {
            let state = state.clone();
            move |event: &MouseDownEvent, _: &mut Window, _: &mut App| {
                state.pending.set(Some(Edge::Menu));
                state.clicked.set(event.button == MouseButton::Left);
            }
        };
        let shown = state.clone();
        let (menu_width, max_height) = (self.menu_width, self.menu_max_height);
        let (entries, header, footer) = (self.entries, self.header, self.footer);
        let on_click = self.on_click;
        let menu_id = id.clone();
        let (opens_on, theme, anchor_style) = (self.opens_on, self.theme, self.anchor_style);

        gpui::base::Popover::new(id.clone())
            .when(shrinks, |popover| popover.min_w_0().max_w_full())
            .anchor(anchor(self.placement, self.alignment))
            .offset(px(gap))
            .when_some(placed.boundary, gpui::base::Popover::boundary)
            .open(open)
            .when_some(out, |popover, out| popover.track_focus(&out))
            .on_open_change({
                let (request, state) = (request.clone(), state.clone());
                move |next, window, cx| {
                    // Astryx's `onClick` hears each press of the trigger,
                    // opening or closing, but not a dismissal elsewhere.
                    if state.clicked.take()
                        && let Some(on_click) = &on_click
                    {
                        on_click(next, window, cx);
                    }
                    request(next, window, cx)
                }
            })
            .trigger_with(move |open, _, _| {
                if !open {
                    shown.shown.set(false);
                }
                div()
                    .relative()
                    .flex()
                    .map(|this| {
                        if refuses {
                            return refuse_press(this);
                        }
                        this.capture_key_down(keys)
                            .capture_action(confirm)
                            .capture_any_mouse_down(pointer)
                    })
                    .child(trigger)
                    .child(measure_trigger.measure_trigger(open))
                    .into_any_element()
            })
            .content(move |_, window, cx| {
                let opening = !state.shown.replace(true);
                if opening {
                    state.held.set(Some(Held {
                        since: cx.background_executor().now(),
                        entered: false,
                    }));
                }
                let named =
                    |name: &str| ElementId::NamedChild(Arc::new(menu_id.clone()), name.into());
                let menu_focus = keyed_focus(named("menu"), window, cx);
                let surface_focus = keyed_focus(named("surface"), window, cx);
                let frame_focus = keyed_focus(named("frame"), window, cx);
                let ordinals: Vec<usize> = state
                    .subs
                    .borrow()
                    .views
                    .iter()
                    .map(|view| view.ordinal)
                    .collect();
                let (entries, mut view) = drilled(entries, &ordinals, label.clone(), cx);
                // A view with a header or footer of its own shows them in
                // place of the menu's.
                let (header, footer) = match view.as_mut() {
                    Some(view) if view.header.is_some() || view.footer.is_some() => {
                        (view.header.take(), view.footer.take())
                    }
                    _ => (header, footer),
                };
                let regions = header.is_some() || footer.is_some();
                let menu_focus = menu_focus.tab_stop(regions);
                let level = if view.is_some() {
                    named(&format!("view-{}", ordinals.len()))
                } else {
                    menu_id.clone()
                };
                let level_label = view
                    .as_ref()
                    .map_or_else(|| label.clone(), |view| view.label.clone());
                let mut build = Build::new(state.clone(), level, size, request.clone(), 0, regions);
                let mut body = Vec::new();
                if let Some(view) = &view {
                    let state = state.clone();
                    let back = DropdownMenuItem::new(view.back.clone())
                        .icon(indicator(Glyph::ChevronLeft, false, window, cx))
                        .close_on_select(false)
                        .on_click(move |_, window, cx| pop_view(&state, window, cx));
                    body.push(build.entry(back.into(), window, cx));
                }
                body.extend(
                    entries
                        .into_iter()
                        .map(|entry| build.entry(entry, window, cx)),
                );
                let stops = Rc::new(build.stops);
                *state.rows.borrow_mut() = Some((stops.clone(), menu_focus.clone()));
                if state.came_open.get() {
                    state.escape.update(Some(request.clone()), true);
                    state.escape.take(&surface_focus, window, cx);
                }
                let target = if opening {
                    let pending = state.pending.take();
                    let edge = pending
                        .filter(|edge| *edge != Edge::Menu)
                        .or(opens_on)
                        .or(pending)
                        .unwrap_or(Edge::First);
                    (!state.came_open.get())
                        .then(|| landing(&stops, edge).unwrap_or_else(|| menu_focus.clone()))
                } else {
                    state.view_focus.take().map(|focus| {
                        match focus {
                            // Past the Back row.
                            ViewFocus::First => landing(&stops[1.min(stops.len())..], Edge::First)
                                .or_else(|| landing(&stops, Edge::First)),
                            ViewFocus::Menu => None,
                        }
                        .unwrap_or_else(|| menu_focus.clone())
                    })
                };
                if let Some(target) = target {
                    window.defer(cx, move |window, cx| window.focus(&target, cx));
                }
                let keys = {
                    let (stops, state, request) = (stops.clone(), state.clone(), request.clone());
                    move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                        if is_tab(event) {
                            state.leaving.set(Some(event.keystroke.modifiers.shift));
                            request(&false, window, cx);
                            cx.stop_propagation();
                            return;
                        }
                        search(&stops, &state, event, window, cx);
                    }
                };
                let scroll = scroll_handle(&named("rows"), window, cx);
                let page = |down: bool| {
                    let (stops, scroll) = (stops.clone(), scroll.clone());
                    move |window: &mut Window, cx: &mut App| page(&stops, &scroll, down, window, cx)
                };
                let (page_up, page_down) = (page(false), page(true));
                let step = |motion: Motion| {
                    let stops = stops.clone();
                    move |window: &mut Window, cx: &mut App| step(&stops, motion, window, cx)
                };
                let (next, previous, first, last) = (
                    step(Motion::Next),
                    step(Motion::Previous),
                    step(Motion::First),
                    step(Motion::Last),
                );
                // In a drilled-in view, Escape and Left go back a level.
                let back = {
                    let state = state.clone();
                    move |window: &mut Window, cx: &mut App| pop_view(&state, window, cx)
                };
                let back_left = back.clone();
                let drilled_in = view.is_some();

                let entering = entrance(menu_id.clone(), true, gap, window, cx);
                let t = cx.tokens();
                let radius = t.radius.container;
                let viewport = window.viewport_size();
                // Astryx keeps a layer `--spacing-4` from the viewport edges.
                let room = viewport.width - px(2.0 * t.space.s4);
                let max_height = max_height
                    .unwrap_or(px(MAX_HEIGHT))
                    .min(viewport.height - px(2.0 * t.space.s4));
                let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
                    .into_iter()
                    .partition(|shadow| shadow.inset);
                let rows = div()
                    .id(named("rows"))
                    .track_focus(&menu_focus)
                    .role(Role::Menu)
                    .aria_label(level_label)
                    .key_context(if regions { REGIONS_CONTEXT } else { CONTEXT })
                    .on_action(move |_: &SelectDown, window, cx| next(window, cx))
                    .on_action(move |_: &SelectUp, window, cx| previous(window, cx))
                    .on_action(move |_: &SelectFirst, window, cx| first(window, cx))
                    .on_action(move |_: &SelectLast, window, cx| last(window, cx))
                    .on_action(move |_: &SelectPageUp, window, cx| page_up(window, cx))
                    .on_action(move |_: &SelectPageDown, window, cx| page_down(window, cx))
                    .capture_key_down(drop_repeats)
                    .when(drilled_in, |this| {
                        this.on_action(move |_: &Cancel, window, cx| back(window, cx))
                            .map(|this| mirror::on_start_arrow(this, back_left))
                    })
                    .on_key_down(keys)
                    .flex()
                    .flex_col()
                    .gap(px(t.space.s0_5))
                    .p(px(t.space.s1))
                    .children(body);
                let body = frame(
                    rows,
                    &scroll,
                    header,
                    footer,
                    max_height,
                    (named("frame"), frame_focus),
                    &t,
                );
                let surface = div()
                    .id(named("surface"))
                    .track_focus(&surface_focus)
                    .relative()
                    .left(px(toward.0 * entering.step))
                    .top(px(toward.1 * entering.step))
                    .when(entering.opacity < 1.0, |this| {
                        this.opacity(entering.opacity)
                    })
                    .flex()
                    .flex_col()
                    .rounded(px(radius))
                    .bg(t.color.background_popover.hsla())
                    .layer_text(&t, window, cx)
                    .max_w(room)
                    .min_w(menu_width.unwrap_or(min_width).min(room))
                    .when(!outset.is_empty(), |this| {
                        this.child(drop_shadows(outset, [radius; 4], 0.0))
                    })
                    // Before the rows, so the shadow paints under them.
                    .when(!inset.is_empty(), |this| {
                        this.child(padding_box(0.0, [radius; 4]).shadow(inset))
                    })
                    .child(fade::publish_backdrop(t.color.background_popover, body, cx))
                    .child(measure_layer.measure_layer())
                    .child(note_surface(state.clone(), 0))
                    .child({
                        let (state, placed) = (state.clone(), measure_layer.clone());
                        canvas(
                            |_, _, _| {},
                            move |_, (), window, _| state.follow_press(placed, request, window),
                        )
                        .absolute()
                        .size_0()
                    });
                let step = (toward.0 * entering.step, toward.1 * entering.step);
                // Themes recolor text in the menu (`astryx-dropdown-menu`).
                scope(
                    scoped_tokens(&t, theme.0, theme.1, cx),
                    measure_layer.exactly(surface, step),
                )
            })
            .when_some(anchor_style, |mut popover, style| {
                popover.style().refine(&style);
                popover
            })
    }
}
/// Where an arrow, Home or End moves focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Motion {
    Next,
    Previous,
    First,
    Last,
}

/// Moves focus between `stops`, as Astryx's `useInternalListFocus`: the
/// arrows wrap around, and from the menu itself go to the first or last row.
pub(super) fn step(stops: &[RowStop], motion: Motion, window: &mut Window, cx: &mut App) {
    let count = stops.len();
    if count == 0 {
        return;
    }
    let current = stops.iter().position(|stop| stop.focus.is_focused(window));
    let target = match motion {
        Motion::Next => current.map_or(0, |i| (i + 1) % count),
        Motion::Previous => current.map_or(count - 1, |i| (i + count - 1) % count),
        Motion::First => 0,
        Motion::Last => count - 1,
    };
    window.focus(&stops[target].focus, cx);
}

/// Moves focus by a page, as Astryx's `focusPage` (`useListFocus.ts`): to
/// the last (or first) row fully in view, or from there one view further on.
/// It never wraps around.
fn page(stops: &[RowStop], scroll: &ScrollHandle, down: bool, window: &mut Window, cx: &mut App) {
    let current = stops.iter().position(|stop| stop.focus.is_focused(window));
    if current.is_none() && !down {
        if let Some(first) = landing(stops, Edge::First) {
            window.focus(&first, cx);
        }
        return;
    }
    let view = scroll.bounds();
    // The rows in view once the content has moved up by `moved`.
    let in_view = |moved: Pixels| {
        let slack = px(1.0);
        let mut rows = (0..stops.len()).filter(|&i| {
            let row = stops[i].bounds.get();
            row.top() - moved >= view.top() - slack && row.bottom() - moved <= view.bottom() + slack
        });
        let count = rows.clone().count();
        let edge = if down { rows.next_back() } else { rows.next() };
        (edge, count)
    };
    let ahead = |row: &usize| current.is_none_or(|at| if down { *row > at } else { *row < at });
    let target = in_view(px(0.0)).0.filter(ahead).or_else(|| {
        let before = scroll.offset();
        let by = if down {
            view.size.height
        } else {
            -view.size.height
        };
        let after = (before.y - by).clamp(-scroll.max_offset().y, px(0.0));
        scroll.set_offset(gpui::point(before.x, after));
        let (edge, count) = in_view(before.y - after);
        edge.filter(ahead).or_else(|| {
            let last = stops.len().checked_sub(1)?;
            Some(match current {
                None => count.clamp(1, last + 1) - 1,
                Some(at) if down => (at + count.max(1)).min(last),
                Some(at) => at.saturating_sub(count.max(1)),
            })
        })
    });
    if let Some(target) = target {
        window.focus(&stops[target].focus, cx);
        window.refresh();
    }
}

/// Keeps a held Enter or Space from the rows: the press that opened the menu
/// goes on repeating into it, and is no choice.
fn drop_repeats(event: &KeyDownEvent, _: &mut Window, cx: &mut App) {
    if event.is_held && matches!(event.keystroke.key.as_str(), "enter" | "space") {
        cx.stop_propagation();
    }
}

/// Moves focus to a row by a printable character typed in the menu, and
/// says whether the key typed one.
fn search(
    stops: &[RowStop],
    state: &MenuState,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let Some(typed) = printable_char(event) else {
        return false;
    };
    let current = stops.iter().position(|stop| stop.focus.is_focused(window));
    if let Some(target) = typeahead(stops, current, state, typed) {
        window.focus(&stops[target].focus, cx);
        cx.stop_propagation();
    }
    true
}

/// Tab or Shift-Tab, with no other modifier.
fn is_tab(event: &KeyDownEvent) -> bool {
    let keystroke = &event.keystroke;
    let modifiers = &keystroke.modifiers;
    keystroke.key == "tab"
        && !(modifiers.control || modifiers.alt || modifiers.platform || modifiers.function)
}

/// The next row whose label starts with what was typed lately, searching
/// on from the focused row.
fn typeahead(
    stops: &[RowStop],
    current: Option<usize>,
    state: &MenuState,
    typed: &str,
) -> Option<usize> {
    state.typed.find(typed, stops.len(), current, |i| {
        Some(stops[i].label.as_ref())
    })
}

/// Builds one level's rows, numbering them and collecting their focus
/// handles.
struct Build {
    state: Rc<MenuState>,
    menu: ElementId,
    size: ElementSize,
    request: OpenChange,
    /// 0 for the menu's own rows (or the drilled-in view in their place),
    /// n for the nth flyout out.
    depth: usize,
    /// Whether the menu shows a header or footer.
    regions: bool,
    stops: Vec<RowStop>,
    rows: usize,
    groups: usize,
    submenus: usize,
}

impl Build {
    fn new(
        state: Rc<MenuState>,
        menu: ElementId,
        size: ElementSize,
        request: OpenChange,
        depth: usize,
        regions: bool,
    ) -> Self {
        Self {
            state,
            menu,
            size,
            request,
            depth,
            regions,
            stops: Vec::new(),
            rows: 0,
            groups: 0,
            submenus: 0,
        }
    }

    fn group_id(&mut self) -> ElementId {
        self.groups += 1;
        ElementId::NamedChild(
            Arc::new(self.menu.clone()),
            format!("group-{}", self.groups).into(),
        )
    }

    fn row_id(&mut self) -> ElementId {
        let id = ElementId::NamedChild(
            Arc::new(self.menu.clone()),
            format!("row-{}", self.rows).into(),
        );
        self.rows += 1;
        id
    }

    /// The row's focus, a stop for the keys. A row that had focus before its
    /// level was replaced gets it back.
    fn focus(
        &mut self,
        id: &ElementId,
        label: &SharedString,
        disabled: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> (ControlFocus, Rc<Cell<Bounds<Pixels>>>) {
        // A disabled row the keys are on shows its focus too.
        let focus = ControlFocus::new(id, false, window, cx);
        let stop = RowStop {
            disabled,
            ..RowStop::new(focus.handle.clone(), label.clone())
        };
        let bounds = stop.bounds.clone();
        self.stops.push(stop);
        let returning = self.state.focus_row.borrow().as_ref() == Some(id);
        if returning {
            self.state.focus_row.take();
            let handle = focus.handle.clone();
            window.defer(cx, move |window, cx| window.focus(&handle, cx));
        }
        (focus, bounds)
    }

    fn entry(&mut self, entry: DropdownMenuEntry, window: &mut Window, cx: &mut App) -> AnyElement {
        match entry {
            DropdownMenuEntry::Item(item) => {
                let destructive = item.variant == DropdownMenuItemVariant::Destructive;
                let (on_click, href) = (item.on_click, item.href);
                let link = href.clone();
                let activate: ClickHandler = Rc::new(move |event, window, cx| {
                    // Astryx's `isModifiedClick`: on a link, such a click is
                    // the browser's.
                    let is_browsers = href.is_some() && event.modifiers().modified();
                    if let Some(on_click) = on_click.as_ref().filter(|_| !is_browsers) {
                        on_click(event, window, cx);
                    }
                    if let Some(href) = &href {
                        open_href(href, cx);
                    }
                });
                self.row(
                    RowContent {
                        kind: RowKind::Item,
                        label: item.label,
                        description: item.description,
                        icon: item.icon.map(|icon| icon.resolve(window, cx)),
                        end: item.end_content,
                        disabled: item.disabled,
                        destructive,
                    },
                    activate,
                    link,
                    item.close_on_select,
                    window,
                    cx,
                )
            }
            DropdownMenuEntry::Checkbox(item) => {
                let (checked, on_change) = (item.checked, item.on_change);
                let activate: ClickHandler = Rc::new(move |_, window, cx| {
                    if let Some(on_change) = &on_change {
                        on_change(&!checked, window, cx);
                    }
                });
                self.row(
                    RowContent {
                        kind: RowKind::Checkbox(checked),
                        label: item.label,
                        description: item.description,
                        icon: item.icon.map(|icon| icon.resolve(window, cx)),
                        end: item.end_content,
                        disabled: item.disabled,
                        destructive: false,
                    },
                    activate,
                    None,
                    item.close_on_select,
                    window,
                    cx,
                )
            }
            DropdownMenuEntry::Radio(group) => {
                let t = cx.tokens();
                let rows: Vec<AnyElement> = group
                    .items
                    .into_iter()
                    .map(|item| {
                        let checked = group.value.as_ref() == Some(&item.value);
                        let (on_change, value) = (group.on_change.clone(), item.value);
                        let activate: ClickHandler = Rc::new(move |_, window, cx| {
                            if let Some(on_change) = &on_change {
                                on_change(&value, window, cx);
                            }
                        });
                        self.row(
                            RowContent {
                                kind: RowKind::Radio(checked),
                                label: item.label,
                                description: item.description,
                                icon: item.icon.map(|icon| icon.resolve(window, cx)),
                                end: item.end_content,
                                disabled: item.disabled,
                                destructive: false,
                            },
                            activate,
                            None,
                            group.close_on_select,
                            window,
                            cx,
                        )
                    })
                    .collect();
                div()
                    .id(self.group_id())
                    .role(Role::RadioGroup)
                    .aria_label(group.label)
                    .flex()
                    .flex_col()
                    .gap(px(t.space.s0_5))
                    .children(rows)
                    .into_any_element()
            }
            DropdownMenuEntry::Group(group) => {
                let rows: Vec<AnyElement> = group
                    .entries
                    .into_iter()
                    .map(|entry| self.entry(entry, window, cx))
                    .collect();
                div()
                    .id(self.group_id())
                    .role(Role::Group)
                    .when_some(group.title.clone(), |this, title| this.aria_label(title))
                    .flex()
                    .flex_col()
                    .when_some(group.title, |this, title| this.child(MenuHeading { title }))
                    .children(rows)
                    .into_any_element()
            }
            DropdownMenuEntry::SubMenu(sub) => self.submenu(sub, window, cx),
            DropdownMenuEntry::Divider => MenuDivider.into_any_element(),
        }
    }

    fn row(
        &mut self,
        content: RowContent,
        activate: ClickHandler,
        link: Option<SharedString>,
        close: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let id = self.row_id();
        let (focus, bounds) = self.focus(&id, &content.label, content.disabled, window, cx);
        let on_middle_click = link.map(|href| {
            let request = self.request.clone();
            Rc::new(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                open_href(&href, cx);
                if close {
                    request(&false, window, cx);
                }
            }) as ClickHandler
        });
        let request = self.request.clone();
        MenuRow {
            id,
            focus,
            bounds,
            size: self.size,
            content,
            on_click: Rc::new(move |event, window, cx| {
                activate(event, window, cx);
                if close {
                    request(&false, window, cx);
                }
            }),
            on_middle_click,
            on_hover: None,
            on_open: None,
            menu: self.state.clone(),
        }
        .into_any_element()
    }

    /// A sub-menu's row, with its flyout beside it while open.
    fn submenu(
        &mut self,
        sub: DropdownMenuSubMenu,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let DropdownMenuSubMenu {
            label,
            description,
            icon,
            disabled,
            has_spinner,
            menu_width,
            on_open_change,
            presentation,
            delay,
            hide_delay,
            header,
            footer,
            entries,
        } = sub;
        let icon = icon.map(|icon| icon.resolve(window, cx));
        let ordinal = self.submenus;
        self.submenus += 1;
        let id = self.row_id();
        let (focus, bounds) = self.focus(&id, &label, disabled, window, cx);
        let depth = self.depth;
        // A drilled-in view takes the place of the menu's own rows; rows in a
        // flyout always fly out.
        let drill = depth == 0 && presentation == DropdownMenuSubMenuPresentation::DrillIn;
        let state = self.state.clone();
        let open = !drill && state.subs.borrow().open_at(depth) == Some(ordinal);
        let target = Rc::new(Target {
            depth,
            ordinal,
            row: focus.handle.clone(),
            row_id: id.clone(),
            on_open_change,
        });
        let on_click: ClickHandler = {
            let (state, target) = (state.clone(), target.clone());
            Rc::new(move |event: &ClickEvent, window, cx| {
                if drill {
                    push_view(&state, &target, event.is_keyboard(), window, cx);
                    return;
                }
                let hovered_at = state
                    .subs
                    .borrow()
                    .flyouts
                    .get(depth)
                    .filter(|flyout| flyout.ordinal == ordinal)
                    .map(|flyout| flyout.hovered_at);
                match hovered_at {
                    // The click that follows a hover-open keeps the flyout
                    // open; a key always lands in it.
                    Some(Some(at)) if at.elapsed() < CLICK_GUARD => {
                        focus_flyout(&state, depth, window)
                    }
                    Some(_) if event.is_keyboard() => focus_flyout(&state, depth, window),
                    Some(_) => {
                        close_flyouts(&state, depth, window, cx);
                        window.focus(&target.row, cx);
                    }
                    None => open_flyout(&state, &target, false, true, window, cx),
                }
            })
        };
        let on_open: Notify = {
            let (state, target) = (state.clone(), target.clone());
            Rc::new(move |window, cx| {
                if disabled {
                } else if drill {
                    push_view(&state, &target, true, window, cx);
                } else {
                    open_flyout(&state, &target, false, true, window, cx);
                }
            })
        };
        let on_hover: HoverHandler = {
            let (state, target) = (state.clone(), target.clone());
            Rc::new(move |hovered: &bool, window, cx| {
                if disabled || drill {
                    return;
                }
                if *hovered {
                    hover_row(&state, &target, delay, window, cx);
                } else {
                    // A real leave lifts the reopen guard early.
                    state.subs.borrow_mut().closed = None;
                    leave(&state, depth, hide_delay, window, cx);
                }
            })
        };
        let end = if has_spinner {
            Spinner::new(ElementId::NamedChild(
                Arc::new(id.clone()),
                "spinner".into(),
            ))
            .size(SpinnerSize::Sm)
            .announced()
            .into_any_element()
        } else {
            indicator(Glyph::ChevronRight, true, window, cx)
        };
        let row = MenuRow {
            id: id.clone(),
            focus,
            bounds,
            size: self.size,
            content: RowContent {
                kind: RowKind::SubMenu(open),
                label: label.clone(),
                description,
                icon,
                end: Some(end),
                disabled,
                destructive: false,
            },
            on_click,
            on_middle_click: None,
            on_hover: Some(on_hover),
            on_open: Some(on_open),
            menu: state.clone(),
        };
        if drill {
            return row.into_any_element();
        }

        let gap = cx.tokens().space.s1;
        let flyout_id = ElementId::NamedChild(Arc::new(id.clone()), "flyout".into());
        let placed = place(
            &flyout_id,
            PopoverPlacement::End,
            PopoverAlignment::Start,
            gap,
            window,
            cx,
        );
        let content = if open {
            Some(flyout(
                FlyoutParts {
                    state,
                    target,
                    id: flyout_id.clone(),
                    level: id,
                    size: self.size,
                    request: self.request.clone(),
                    regions: self.regions,
                    label,
                    entries,
                    header,
                    footer,
                    menu_width,
                    hide_delay,
                    placed: placed.clone(),
                    gap,
                },
                window,
                cx,
            ))
        } else {
            entrance(flyout_id.clone(), false, gap, window, cx);
            None
        };
        Popup::new(
            flyout_id,
            div()
                .relative()
                .w_full()
                .child(row)
                .child(placed.measure_trigger(open)),
        )
        .anchor(anchor(PopoverPlacement::End, PopoverAlignment::Start))
        .offset(px(gap))
        .w_full()
        .when_some(placed.boundary, Popup::boundary)
        .when_some(content, Popup::content)
        .into_any_element()
    }
}

/// A sub-menu's place in the menu, for opening and closing it.
struct Target {
    /// The level its row is in.
    depth: usize,
    /// Which sub-menu of that level.
    ordinal: usize,
    row: FocusHandle,
    row_id: ElementId,
    on_open_change: Option<OpenChange>,
}

/// Opens the flyout of `target`, closing any other open from its level, or
/// lands focus in it when it is already open.
fn open_flyout(
    state: &MenuState,
    target: &Target,
    by_hover: bool,
    focus_first: bool,
    window: &mut Window,
    cx: &mut App,
) {
    {
        let subs = state.subs.borrow();
        // Its own level closed while a hover waited.
        if subs.flyouts.len() < target.depth {
            return;
        }
        if subs.open_at(target.depth) == Some(target.ordinal) {
            drop(subs);
            if focus_first {
                focus_flyout(state, target.depth, window);
            }
            return;
        }
    }
    close_flyouts(state, target.depth, window, cx);
    state.subs.borrow_mut().flyouts.push(Flyout {
        ordinal: target.ordinal,
        hovered_at: by_hover.then(Instant::now),
        row: target.row.clone(),
        frame: None,
        on_open_change: target.on_open_change.clone(),
        _layer: GlobalState::register_deferred_popover(cx),
    });
    if focus_first {
        state.focus_first.set(Some(target.depth + 1));
    }
    if let Some(on_open_change) = &target.on_open_change {
        on_open_change(&true, window, cx);
    }
    window.refresh();
}

/// Lands focus on the first row of the open flyout of level `depth`, which
/// confirms a hover-open.
fn focus_flyout(state: &MenuState, depth: usize, window: &mut Window) {
    if let Some(flyout) = state.subs.borrow_mut().flyouts.get_mut(depth) {
        flyout.hovered_at = None;
    }
    state.focus_first.set(Some(depth + 1));
    window.refresh();
}

/// Closes the flyout open from level `depth` and every one beyond it.
fn close_flyouts(state: &MenuState, depth: usize, window: &mut Window, cx: &mut App) {
    let closed: Vec<Flyout> = {
        let mut subs = state.subs.borrow_mut();
        if subs.flyouts.len() <= depth {
            return;
        }
        let closed: Vec<Flyout> = subs.flyouts.drain(depth..).collect();
        subs.closed = Some((depth, closed[0].ordinal, Instant::now()));
        closed
    };
    for flyout in closed.iter().rev() {
        if let Some(on_open_change) = &flyout.on_open_change {
            on_open_change(&false, window, cx);
        }
    }
    window.refresh();
}

/// Forgets every open sub-menu as the menu closes, telling each it closed.
fn close_all(state: &MenuState, window: &mut Window, cx: &mut App) {
    let subs = state.subs.take();
    state.focus_first.set(None);
    state.view_focus.set(None);
    state.focus_row.take();
    let closed: Vec<OpenChange> = subs
        .flyouts
        .iter()
        .rev()
        .filter_map(|flyout| flyout.on_open_change.clone())
        .chain(
            subs.views
                .iter()
                .rev()
                .filter_map(|view| view.on_open_change.clone()),
        )
        .collect();
    if !closed.is_empty() {
        window.defer(cx, move |window, cx| {
            for on_open_change in &closed {
                on_open_change(&false, window, cx);
            }
        });
    }
}

/// Shows the drilled-in view of `target` in place of the menu's rows.
fn push_view(
    state: &MenuState,
    target: &Target,
    keyboard: bool,
    window: &mut Window,
    cx: &mut App,
) {
    close_flyouts(state, 0, window, cx);
    state.subs.borrow_mut().views.push(Drill {
        ordinal: target.ordinal,
        row: target.row_id.clone(),
        on_open_change: target.on_open_change.clone(),
    });
    state.view_focus.set(Some(if keyboard {
        ViewFocus::First
    } else {
        ViewFocus::Menu
    }));
    if let Some(on_open_change) = &target.on_open_change {
        on_open_change(&true, window, cx);
    }
    window.refresh();
}

/// Goes back from the shown drilled-in view, focusing the row it came from.
fn pop_view(state: &MenuState, window: &mut Window, cx: &mut App) {
    close_flyouts(state, 0, window, cx);
    let Some(view) = state.subs.borrow_mut().views.pop() else {
        return;
    };
    *state.focus_row.borrow_mut() = Some(view.row);
    if let Some(on_open_change) = &view.on_open_change {
        on_open_change(&false, window, cx);
    }
    window.refresh();
}

/// Runs `run` after `delay`, replacing the timer of level `depth`.
fn schedule(
    state: &MenuState,
    depth: usize,
    delay: Duration,
    window: &mut Window,
    cx: &mut App,
    run: impl FnOnce(&mut Window, &mut App) + 'static,
) {
    let timer = window.spawn(cx, async move |cx| {
        cx.background_executor().timer(delay).await;
        let _ = cx.update(|window, cx| {
            run(window, cx);
            window.refresh();
        });
    });
    let mut subs = state.subs.borrow_mut();
    if subs.timers.len() <= depth {
        subs.timers.resize_with(depth + 1, || None);
    }
    subs.timers[depth] = Some(timer);
}

/// A pointer entering a sub-menu's row opens its flyout after `delay`.
fn hover_row(
    state: &Rc<MenuState>,
    target: &Rc<Target>,
    delay: Duration,
    window: &mut Window,
    cx: &mut App,
) {
    let (open, suppressed) = {
        let subs = state.subs.borrow();
        (
            subs.open_at(target.depth) == Some(target.ordinal),
            subs.closed.is_some_and(|(depth, ordinal, at)| {
                depth == target.depth && ordinal == target.ordinal && at.elapsed() < REOPEN_SUPPRESS
            }),
        )
    };
    if open {
        state.subs.borrow_mut().cancel(target.depth);
        return;
    }
    if suppressed {
        return;
    }
    let depth = target.depth;
    let (pending, target) = (state.clone(), target.clone());
    let open = move |window: &mut Window, cx: &mut App| {
        open_flyout(&pending, &target, true, false, window, cx)
    };
    if delay.is_zero() {
        state.subs.borrow_mut().cancel(depth);
        open(window, cx);
    } else {
        schedule(state, depth, delay, window, cx, open);
    }
}

/// Closes the hover-opened flyout of level `depth` once a pointer has been
/// away from it and its row for `delay`, unless the pointer is still on its
/// way into it (`useMenuHover.ts`'s safe triangle, from where it left).
fn leave(state: &Rc<MenuState>, depth: usize, delay: Duration, window: &mut Window, cx: &mut App) {
    let apex = window.mouse_position();
    leave_from(state, depth, delay, apex, window, cx);
}

fn leave_from(
    state: &Rc<MenuState>,
    depth: usize,
    delay: Duration,
    apex: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let pending = state.clone();
    schedule(state, depth, delay, window, cx, move |window, cx| {
        let keep = {
            let subs = pending.subs.borrow();
            let Some(flyout) = subs.flyouts.get(depth) else {
                return;
            };
            // A flyout a click or a key opened, or a click confirmed, stays;
            // so does one with focus in its header or footer, keeping what
            // was typed there.
            flyout.hovered_at.is_none()
                || flyout
                    .frame
                    .as_ref()
                    .is_some_and(|frame| frame.contains_focused(window, cx))
        };
        let pointer = window.mouse_position();
        // So does one a pointer went on into, or into a flyout beyond it.
        if keep || pending.over_surfaces(depth + 1, pointer) {
            return;
        }
        let surface = pending.surfaces.borrow().get(depth + 1).copied();
        if surface.is_some_and(|surface| heading_for(pointer, apex, surface)) {
            leave_from(&pending, depth, delay, apex, window, cx);
            return;
        }
        close_flyouts(&pending, depth, window, cx);
    });
}

/// Slack on the flyout's near edge, so a pointer skimming its corners still
/// counts as heading for it (`SAFE_TRIANGLE_PADDING_PX`).
const SAFE_TRIANGLE_PADDING: f32 = 8.0;

/// Whether `point` lies in the triangle from `apex` to the edge of `flyout`
/// facing it: a pointer there is still heading for the flyout.
pub(super) fn heading_for(
    point: Point<Pixels>,
    apex: Point<Pixels>,
    flyout: Bounds<Pixels>,
) -> bool {
    let f = |p: Point<Pixels>| (f32::from(p.x), f32::from(p.y));
    let (p, a) = (f(point), f(apex));
    let (left, top) = f(flyout.origin);
    let (right, bottom) = f(flyout.bottom_right());
    let pad = SAFE_TRIANGLE_PADDING;
    let (b, c) = if a.0 <= left {
        ((left, top - pad), (left, bottom + pad))
    } else if a.0 >= right {
        ((right, top - pad), (right, bottom + pad))
    } else if a.1 <= top {
        ((left - pad, top), (right + pad, top))
    } else if a.1 >= bottom {
        ((left - pad, bottom), (right + pad, bottom))
    } else {
        return false;
    };
    let sign = |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| {
        (p1.0 - p3.0) * (p2.1 - p3.1) - (p2.0 - p3.0) * (p1.1 - p3.1)
    };
    let d = [sign(p, a, b), sign(p, b, c), sign(p, c, a)];
    !(d.iter().any(|&d| d < 0.0) && d.iter().any(|&d| d > 0.0))
}
/// What a flyout is built from.
struct FlyoutParts {
    state: Rc<MenuState>,
    target: Rc<Target>,
    id: ElementId,
    /// Its rows' parent id: the sub-menu's row.
    level: ElementId,
    size: ElementSize,
    request: OpenChange,
    /// Whether the menu shows a header or footer.
    regions: bool,
    label: SharedString,
    entries: Vec<DropdownMenuEntry>,
    header: Option<AnyElement>,
    footer: Option<AnyElement>,
    menu_width: Option<Pixels>,
    hide_delay: Duration,
    placed: Placed,
    gap: f32,
}

/// A sub-menu's flyout (`DropdownMenuSubMenu.tsx` `flyoutStyles`): a menu
/// surface of its own beside the row, with the menu's keys.
fn flyout(parts: FlyoutParts, window: &mut Window, cx: &mut App) -> AnyElement {
    let FlyoutParts {
        state,
        target,
        id,
        level,
        size,
        request,
        regions: menu_regions,
        label,
        entries,
        header,
        footer,
        menu_width,
        hide_delay,
        placed,
        gap,
    } = parts;
    let depth = target.depth;
    let regions = header.is_some() || footer.is_some();
    let named = |name: &str| ElementId::NamedChild(Arc::new(id.clone()), name.into());
    let menu_focus = keyed_focus(named("menu"), window, cx).tab_stop(regions);
    let frame_focus = keyed_focus(named("frame"), window, cx);
    let mut build = Build::new(
        state.clone(),
        level,
        size,
        request.clone(),
        depth + 1,
        menu_regions,
    );
    let rows: Vec<AnyElement> = entries
        .into_iter()
        .map(|entry| build.entry(entry, window, cx))
        .collect();
    let stops = Rc::new(build.stops);
    if let Some(flyout) = state.subs.borrow_mut().flyouts.get_mut(depth) {
        flyout.frame = regions.then(|| frame_focus.clone());
    }
    if state.focus_first.get() == Some(depth + 1) {
        state.focus_first.set(None);
        let first = landing(&stops, Edge::First).unwrap_or_else(|| menu_focus.clone());
        window.defer(cx, move |window, cx| window.focus(&first, cx));
    }
    let keys = {
        let (stops, state) = (stops.clone(), state.clone());
        move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
            if is_tab(event) {
                // With its own header or footer, the frame walks them.
                if regions {
                    return;
                }
                if menu_regions {
                    // The menu's regions go on from the row this stack
                    // opened from.
                    let row = state.subs.borrow().flyouts.first().map(|f| f.row.clone());
                    close_flyouts(&state, 0, window, cx);
                    if let Some(row) = row {
                        window.focus(&row, cx);
                    }
                } else {
                    state.leaving.set(Some(event.keystroke.modifiers.shift));
                    request(&false, window, cx);
                }
                cx.stop_propagation();
                return;
            }
            // A flyout owns what is typed in it: the menu behind it does not
            // search as well.
            if search(&stops, &state, event, window, cx) {
                cx.stop_propagation();
            }
        }
    };
    let step = |motion: Motion| {
        let stops = stops.clone();
        move |window: &mut Window, cx: &mut App| step(&stops, motion, window, cx)
    };
    let (next, previous, first, last) = (
        step(Motion::Next),
        step(Motion::Previous),
        step(Motion::First),
        step(Motion::Last),
    );
    let scroll = scroll_handle(&named("rows"), window, cx);
    let page = |down: bool| {
        let (stops, scroll) = (stops.clone(), scroll.clone());
        move |window: &mut Window, cx: &mut App| page(&stops, &scroll, down, window, cx)
    };
    let (page_up, page_down) = (page(false), page(true));
    let close = {
        let state = state.clone();
        move |window: &mut Window, cx: &mut App| {
            close_flyouts(&state, target.depth, window, cx);
            window.focus(&target.row, cx);
        }
    };
    let close_left = close.clone();
    let hover = {
        let state = state.clone();
        move |hovered: &bool, window: &mut Window, cx: &mut App| {
            if *hovered {
                state.subs.borrow_mut().cancel_through(depth);
            } else {
                leave(&state, depth, hide_delay, window, cx);
            }
        }
    };
    // A press outside every surface closes the flyouts, so the menu's
    // popover, which waits for popups opened inside it, closes too.
    let press_out = {
        let state = state.clone();
        move |event: &MouseDownEvent, window: &mut Window, cx: &mut App| {
            if !state.over_surfaces(0, event.position) {
                close_flyouts(&state, 0, window, cx);
            }
        }
    };

    let entering = entrance(id.clone(), true, gap, window, cx);
    let toward = toward(placed.side, cx);
    let t = cx.tokens();
    let radius = t.radius.container;
    let viewport = window.viewport_size();
    let room = viewport.width - px(2.0 * t.space.s4);
    let max_height = px(MAX_HEIGHT).min(viewport.height - px(2.0 * t.space.s4));
    let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
        .into_iter()
        .partition(|shadow| shadow.inset);
    let rows = div()
        .id(named("rows"))
        .track_focus(&menu_focus)
        .role(Role::Menu)
        .aria_label(label)
        .key_context(FLYOUT_CONTEXT)
        .on_action(move |_: &SelectDown, window, cx| next(window, cx))
        .on_action(move |_: &SelectUp, window, cx| previous(window, cx))
        .on_action(move |_: &SelectFirst, window, cx| first(window, cx))
        .on_action(move |_: &SelectLast, window, cx| last(window, cx))
        .on_action(move |_: &SelectPageUp, window, cx| page_up(window, cx))
        .on_action(move |_: &SelectPageDown, window, cx| page_down(window, cx))
        .capture_key_down(drop_repeats)
        .map(|this| mirror::on_start_arrow(this, close_left))
        .on_key_down(keys)
        .flex()
        .flex_col()
        .gap(px(t.space.s0_5))
        .p(px(t.space.s1))
        .children(rows);
    let body = frame(
        rows,
        &scroll,
        header,
        footer,
        max_height,
        (named("frame"), frame_focus),
        &t,
    );
    let surface = div()
        .id(named("surface"))
        .relative()
        .left(px(toward.0 * entering.step))
        .top(px(toward.1 * entering.step))
        .when(entering.opacity < 1.0, |this| {
            this.opacity(entering.opacity)
        })
        .flex()
        .flex_col()
        .rounded(px(radius))
        .bg(t.color.background_popover.hsla())
        .layer_text(&t, window, cx)
        .max_w(room)
        .min_w(menu_width.unwrap_or(px(FLYOUT_MIN_WIDTH)).min(room))
        .on_action(move |_: &Cancel, window, cx| close(window, cx))
        .on_hover(hover)
        .when(depth == 0, |this| this.on_mouse_down_out(press_out))
        .when(!outset.is_empty(), |this| {
            this.child(drop_shadows(outset, [radius; 4], 0.0))
        })
        .when(!inset.is_empty(), |this| {
            this.child(padding_box(0.0, [radius; 4]).shadow(inset))
        })
        .child(fade::publish_backdrop(t.color.background_popover, body, cx))
        .child(placed.measure_layer())
        .child(note_surface(state, depth + 1));
    let step = (toward.0 * entering.step, toward.1 * entering.step);
    let props = [("presentation", "popover")];
    scope(
        scoped_tokens(&t, Component::DropdownMenu, &props, cx),
        placed.exactly(surface, step),
    )
}

/// The rows alone, capped at `max_height` and scrolling; or, with a header
/// or footer, one column under the cap where the regions keep their height
/// and the rows scroll between them, and Tab walks the column's stops.
fn frame(
    rows: Stateful<Div>,
    scroll: &ScrollHandle,
    header: Option<AnyElement>,
    footer: Option<AnyElement>,
    max_height: Pixels,
    trap: (ElementId, FocusHandle),
    t: &Tokens,
) -> AnyElement {
    let rows = rows
        .overflow_y_scroll()
        .track_scroll(scroll)
        .contain_scroll(scroll)
        .show_scrollbar(scroll);
    if header.is_none() && footer.is_none() {
        return rows.max_h(max_height).into_any_element();
    }
    // A block in Astryx, where a control (inline-flex) keeps its own width.
    let region = |content: AnyElement| {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .items_start()
            .p(px(t.space.s1))
            .child(content)
    };
    div()
        .flex()
        .flex_col()
        .max_h(max_height)
        .on_key_down(walk_regions)
        .when_some(header, |this, header| this.child(region(header)))
        .child(rows.flex_grow(1.0).flex_shrink(1.0).min_h_0())
        .when_some(footer, |this, footer| this.child(region(footer)))
        .focus_trap(trap.0, &trap.1)
        .into_any_element()
}

/// Tab and Shift-Tab in a frame the menu's own binding keeps them from:
/// moves focus as the window's root does, inside the frame's focus trap.
fn walk_regions(event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
    if !is_tab(event) {
        return;
    }
    if move_on(event.keystroke.modifiers.shift, window, cx) {
        cx.stop_propagation();
    }
}

/// Moves focus on, or `back`, as Tab does in the window's root; false where
/// there is none.
fn move_on(back: bool, window: &mut Window, cx: &mut App) -> bool {
    let name = if back { "root::TabPrev" } else { "root::Tab" };
    let Ok(action) = cx.build_action(name, None) else {
        return false;
    };
    window.dispatch_action(action, cx);
    true
}

/// Notes a surface's bounds as `index` of the shown surfaces.
fn note_surface(state: Rc<MenuState>, index: usize) -> impl IntoElement {
    canvas(
        move |bounds, _, _| {
            let mut surfaces = state.surfaces.borrow_mut();
            if surfaces.len() <= index {
                surfaces.resize(index + 1, Bounds::default());
            }
            surfaces[index] = bounds;
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn keyed_focus(id: ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(id, cx, |_, cx| cx.focus_handle().tab_stop(false))
        .read(cx)
        .clone()
}

/// A chevron in a 1rem box, mirrored right to left: a sub-menu's
/// (`themed`, as `dropdown-menu-indicator-icon`) or the Back row's.
fn indicator(glyph: Glyph, themed: bool, window: &Window, cx: &App) -> AnyElement {
    let t = cx.tokens();
    let color = if themed {
        t.component(Component::DropdownMenuIndicatorIcon, &[])
            .color(Property::Color, t.color.icon_secondary)
            .unwrap_or(t.color.icon_secondary)
    } else {
        t.color.icon_secondary
    };
    let rem = f32::from(window.rem_size());
    let degrees = if LayoutDirection::global(cx).is_rtl() {
        180.0
    } else {
        0.0
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(rem))
        .text_color(color.hsla())
        .child(current_color_icon(
            glyph.of(cx.theme().astryx().icons),
            rem,
            degrees,
        ))
        .into_any_element()
}

/// What a drilled-in view shows besides its rows.
struct Drilled {
    label: SharedString,
    back: SharedString,
    header: Option<AnyElement>,
    footer: Option<AnyElement>,
}

/// The rows the menu shows: its own, or the drilled-in view's at the end of
/// `ordinals` (each a sub-menu of the level before), with what names it.
fn drilled(
    mut entries: Vec<DropdownMenuEntry>,
    ordinals: &[usize],
    mut parent: SharedString,
    cx: &App,
) -> (Vec<DropdownMenuEntry>, Option<Drilled>) {
    let mut view = None;
    for &ordinal in ordinals {
        let Some(sub) = take_submenu(entries, ordinal) else {
            return (Vec::new(), view);
        };
        let back = translate(
            cx,
            "@astryx.dropdownMenu.backTo",
            &[("parent", parent.clone().into())],
        );
        parent = sub.label.clone();
        view = Some(Drilled {
            label: sub.label,
            back,
            header: sub.header,
            footer: sub.footer,
        });
        entries = sub.entries;
    }
    (entries, view)
}

/// The `ordinal`th sub-menu among `entries`, counted as [`Build`] numbers
/// them: in order, through groups.
fn take_submenu(entries: Vec<DropdownMenuEntry>, ordinal: usize) -> Option<DropdownMenuSubMenu> {
    fn walk(
        entries: Vec<DropdownMenuEntry>,
        ordinal: usize,
        seen: &mut usize,
    ) -> Option<DropdownMenuSubMenu> {
        for entry in entries {
            match entry {
                DropdownMenuEntry::SubMenu(sub) => {
                    if *seen == ordinal {
                        return Some(sub);
                    }
                    *seen += 1;
                }
                DropdownMenuEntry::Group(group) => {
                    if let Some(sub) = walk(group.entries, ordinal, seen) {
                        return Some(sub);
                    }
                }
                _ => {}
            }
        }
        None
    }
    walk(entries, ordinal, &mut 0)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowKind {
    Item,
    Checkbox(bool),
    Radio(bool),
    /// A sub-menu's row, and whether its flyout is open.
    SubMenu(bool),
}

struct RowContent {
    kind: RowKind,
    label: SharedString,
    description: Option<SharedString>,
    icon: Option<AnyElement>,
    end: Option<AnyElement>,
    disabled: bool,
    destructive: bool,
}

/// One row, drawn as it renders so it reads the menu's scoped tokens.
#[derive(IntoElement)]
struct MenuRow {
    id: ElementId,
    focus: ControlFocus,
    /// Notes where it is drawn, for paging.
    bounds: Rc<Cell<Bounds<Pixels>>>,
    size: ElementSize,
    content: RowContent,
    on_click: ClickHandler,
    /// A link's own middle click, which closes the menu as a click does.
    on_middle_click: Option<ClickHandler>,
    /// A sub-menu row's hover intent.
    on_hover: Option<HoverHandler>,
    /// What Right does on a sub-menu row.
    on_open: Option<Notify>,
    menu: Rc<MenuState>,
}

/// Picks a row by letting go of the button its `menu` opened under.
fn release_on_row(
    menu: &MenuState,
    event: &MouseUpEvent,
    pick: impl FnOnce(&ClickEvent, &mut Window, &mut App),
    window: &mut Window,
    cx: &mut App,
) {
    if !menu.releasing.take() {
        return;
    }
    let click = ClickEvent::Mouse(MouseClickEvent {
        down: MouseDownEvent {
            button: event.button,
            position: event.position,
            modifiers: event.modifiers,
            click_count: event.click_count,
            first_mouse: false,
        },
        up: event.clone(),
    });
    pick(&click, window, cx);
}

impl RenderOnce for MenuRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            focus: ring,
            bounds,
            size,
            content,
            on_click,
            on_middle_click,
            on_hover,
            on_open,
            menu,
        } = self;
        // A sub-menu's row opens its flyout, where a click also closes it.
        let on_release: ClickHandler = match (&content.kind, &on_open) {
            (RowKind::SubMenu(true), _) => Rc::new(|_, _, _| {}),
            (RowKind::SubMenu(false), Some(open)) => {
                let open = open.clone();
                Rc::new(move |_, window, cx| open(window, cx))
            }
            _ => on_click.clone(),
        };
        let RowContent {
            kind,
            label,
            description,
            icon,
            end,
            disabled,
            destructive,
        } = content;
        let base = cx.tokens();
        let mut props = vec![("size", size.astryx_name())];
        if destructive {
            props.push(("variant", "destructive"));
        }
        let t = scoped_tokens(&base, Component::DropdownMenuItem, &props, cx)
            .unwrap_or_else(|| base.clone());
        let c = &t.color;
        // `menuRowCorners`: the menu's radius less its padding.
        let corner = (t.radius.container - t.space.s1).max(0.0);
        // `DropdownMenuItem`'s block padding by size; checkbox and radio rows
        // keep `Item`'s balanced `--spacing-2` at every size.
        let block = match (kind, size) {
            (RowKind::Item | RowKind::SubMenu(_), ElementSize::Sm) => t.space.s1,
            (RowKind::Item | RowKind::SubMenu(_), ElementSize::Md) => t.space.s1_5,
            _ => t.space.s2,
        };
        let (primary, secondary) = if destructive {
            (c.text_error, c.text_error)
        } else {
            (c.text_primary, c.text_secondary)
        };
        // A named icon is Astryx's `Icon` in the secondary or error icon
        // color, not the text's.
        let icon_color = if destructive {
            c.icon_error
        } else {
            c.icon_secondary
        };
        let handle = ring.handle.clone();
        let focused = handle.is_focused(window);
        let group = hover_group("dropdown-menu-row", &id);
        // Astryx fades a disabled row to half as a whole, and Item fades its
        // label and end content to half again inside it; the indicator fades
        // itself as a disabled control, inside the row. GPUI fades each
        // element on its own, so each part takes its combined opacity: the
        // indicator, whose fill would show through its faded border, paints
        // its faded look itself.
        let whole = if disabled { 0.5 } else { 1.0 };
        let fade = disabled.then(|| Fade::new(0.25, cx));
        let indicator_size = if size == ElementSize::Sm {
            ControlSize::Sm
        } else {
            ControlSize::Md
        };
        let marker = match kind {
            RowKind::Item | RowKind::SubMenu(_) => None,
            RowKind::Checkbox(checked) => {
                let state = if checked {
                    CheckboxState::Checked
                } else {
                    CheckboxState::Unchecked
                };
                Some(
                    checkbox::indicator(
                        indicator_size,
                        state,
                        disabled,
                        false,
                        fade,
                        None,
                        group.clone(),
                        cx,
                    )
                    .into_any_element(),
                )
            }
            RowKind::Radio(checked) => {
                let mut props = vec![("size", indicator_size.astryx_name())];
                if checked {
                    props.push(("checked", "checked"));
                }
                if disabled {
                    props.push(("disabled", "disabled"));
                }
                let radio_t = scoped_tokens(&base, Component::DropdownMenuRadio, &props, cx);
                Some(scope(
                    radio_t,
                    radio::indicator(
                        indicator_size,
                        checked,
                        disabled,
                        fade,
                        None,
                        group.clone(),
                        cx,
                    ),
                ))
            }
        };
        let role = match kind {
            RowKind::Item | RowKind::SubMenu(_) => Role::MenuItem,
            RowKind::Checkbox(_) => Role::MenuItemCheckBox,
            RowKind::Radio(_) => Role::MenuItemRadio,
        };
        let rem = f32::from(window.rem_size());
        let row_fade =
            |element: crate::mirror::Div| element.when(disabled, |this| this.opacity(0.5));
        let dim = |element: crate::mirror::Div| element.when(disabled, |this| this.opacity(0.25));
        let pressed = c.overlay_pressed.hsla();

        div().group(group).w_full().child(
            mirror::Button::new(id)
                .role(role)
                .track_focus(&handle)
                // Rows are reached with the arrow keys, never Tab.
                .tab_stop(false)
                .disabled(disabled)
                .accessibility_label(label.clone())
                .when_some(description.clone(), |this, description| {
                    this.aria_description(description)
                })
                .map(|this| match kind {
                    RowKind::Checkbox(checked) | RowKind::Radio(checked) => {
                        this.aria_toggled(checked.into())
                    }
                    RowKind::SubMenu(open) => this
                        .aria_expanded(open)
                        .aria(|node| node.set_has_popup(HasPopup::Menu)),
                    RowKind::Item => this,
                })
                .relative()
                .w_full()
                .flex_row()
                .justify_start()
                .items_center()
                .gap(px(t.space.s2))
                .px(px(t.space.s2))
                .py(px(block))
                .rounded(px(corner))
                .font_stack(cx.theme().body_font())
                .font_weight(FontWeight(t.font.weight.normal))
                .text_color(primary.hsla())
                // An open sub-menu's row stays lit while focus is in its flyout.
                .when(focused || kind == RowKind::SubMenu(true), |this| {
                    this.bg(c.overlay_hover.with_alpha_factor(whole).hsla())
                })
                .when_some(on_hover, |this, on_hover| {
                    this.on_hover(move |hovered, window, cx| on_hover(hovered, window, cx))
                })
                .when_some(on_open, |this, on_open| {
                    mirror::on_end_arrow(this, move |window, cx| on_open(window, cx))
                })
                .when(!disabled, |this| {
                    this.active(move |style| style.bg(pressed))
                        .on_mouse_move(move |_, window, cx| {
                            if !handle.is_focused(window) {
                                window.focus(&handle, cx);
                            }
                        })
                        .cursor_pointer()
                        .map(|this| {
                            [MouseButton::Left, MouseButton::Right].into_iter().fold(
                                this,
                                |this, button| {
                                    let (menu, pick) = (menu.clone(), on_release.clone());
                                    this.on_mouse_up(button, move |event, window, cx| {
                                        release_on_row(
                                            &menu,
                                            event,
                                            |click, window, cx| pick(click, window, cx),
                                            window,
                                            cx,
                                        );
                                    })
                                },
                            )
                        })
                })
                .when_some(
                    on_middle_click.filter(|_| !disabled),
                    |this, on_middle_click| {
                        this.on_middle_click(move |event, window, cx| {
                            on_middle_click(event, window, cx);
                        })
                    },
                )
                .on_click(move |event, window, cx| on_click(event, window, cx))
                .children(marker)
                .when_some(icon, |this, icon| {
                    this.child(row_fade(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(rem))
                            .text_size(px(rem))
                            .text_color(icon_color.hsla())
                            .child(icon),
                    ))
                })
                .child(dim(div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().type_style(&t.text.body).child(wrapped_text(label)))
                    .when_some(description, |this, description| {
                        this.child(
                            div()
                                .type_style(&t.text.supporting)
                                .text_color(secondary.hsla())
                                .child(wrapped_text(description)),
                        )
                    })))
                .when_some(end, |this, end| {
                    this.child(dim(div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .ml_auto()
                        .child(end)))
                })
                .child(
                    canvas(move |at, _, _| bounds.set(at), |_, (), _, _| {})
                        .absolute()
                        .inset_0(),
                )
                .children(ring.inset_ring(
                    &t,
                    t.focus.outline_color.with_alpha_factor(whole),
                    corner,
                )),
        )
    }
}

/// A group's heading (`dropdown-menu-section-heading`).
#[derive(IntoElement)]
struct MenuHeading {
    title: SharedString,
}

impl RenderOnce for MenuHeading {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let t =
            scoped_tokens(&base, Component::DropdownMenuSectionHeading, &[], cx).unwrap_or(base);
        div()
            .py(px(t.space.s1))
            .px(px(t.space.s2))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.supporting)
            .font_weight(FontWeight(t.font.weight.normal))
            .text_color(t.color.text_secondary.hsla())
            .child(wrapped_text(self.title))
    }
}

/// A divider with `--spacing-1` above and below (`dropdown-menu-divider`).
#[derive(IntoElement)]
struct MenuDivider;

impl RenderOnce for MenuDivider {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .my(px(cx.tokens().space.s1))
            .child(Divider::horizontal())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropdown_menu_builder() {
        let menu = DropdownMenu::new("actions")
            .button(Button::new("button", "Actions"))
            .has_chevron(false)
            .open(true)
            .on_open_change(|_, _, _| {})
            .menu_width(px(220.0))
            .menu_max_height(px(160.0))
            .placement(PopoverPlacement::Above)
            .alignment(PopoverAlignment::End)
            .child(DropdownMenuItem::new("Edit"))
            .child(DropdownMenuDivider::new())
            .child(
                DropdownMenuGroup::new()
                    .title("Sort")
                    .child(DropdownMenuItem::new("Name")),
            )
            .child(DropdownMenuCheckboxItem::new("Owner").checked(true))
            .child(
                DropdownMenuRadioGroup::new("View")
                    .value("list")
                    .child(DropdownMenuRadioItem::new("list", "List")),
            );
        assert!(menu.button.is_some() && !menu.has_chevron);
        assert_eq!(menu.open, Some(true));
        assert!(menu.on_open_change.is_some());
        assert_eq!(menu.menu_width, Some(px(220.0)));
        assert_eq!(menu.menu_max_height, Some(px(160.0)));
        assert_eq!(menu.placement, PopoverPlacement::Above);
        assert_eq!(menu.alignment, PopoverAlignment::End);
        assert_eq!(menu.entries.len(), 5);
        assert!(matches!(menu.entries[1], DropdownMenuEntry::Divider));
    }

    #[test]
    fn row_builders_keep_astryx_defaults() {
        let item = DropdownMenuItem::new("Delete")
            .description("Moves it to the trash")
            .variant(DropdownMenuItemVariant::Destructive)
            .disabled(true)
            .href("https://example.com");
        assert!(item.close_on_select, "an action closes the menu");
        assert_eq!(item.variant, DropdownMenuItemVariant::Destructive);
        assert!(item.disabled && item.href.is_some() && item.description.is_some());
        let checkbox = DropdownMenuCheckboxItem::new("Owner").checked(true);
        assert!(!checkbox.close_on_select, "a toggle keeps the menu open");
        assert!(checkbox.checked);
        let radios = DropdownMenuRadioGroup::new("View").value("grid");
        assert!(radios.close_on_select, "a choice closes the menu");
        assert_eq!(radios.value.as_deref(), Some("grid"));
        assert!(DropdownMenuGroup::new().title("").title.is_none());
    }

    #[test]
    fn rows_take_named_icons() {
        let item = DropdownMenuItem::new("Find").icon_named("search");
        assert!(matches!(item.icon, Some(IconSlot::Glyph(Glyph::Search))));
        let item = DropdownMenuCheckboxItem::new("Filters").icon_named("nope");
        assert!(item.icon.is_none(), "an unknown name draws nothing");
        let item = DropdownMenuRadioItem::new("done", "Done").icon_named("check");
        assert!(matches!(item.icon, Some(IconSlot::Glyph(Glyph::Check))));
        let sub = DropdownMenuSubMenu::new("Sort").icon_named("funnel");
        assert!(matches!(sub.icon, Some(IconSlot::Glyph(Glyph::Funnel))));
    }

    #[test]
    fn submenu_builder_keeps_astryx_defaults() {
        let sub = DropdownMenuSubMenu::new("Share");
        assert_eq!(sub.presentation, DropdownMenuSubMenuPresentation::Adaptive);
        assert_eq!(sub.delay, Duration::from_millis(150));
        assert_eq!(sub.hide_delay, Duration::from_millis(200));
        let sub = sub
            .description("With others")
            .disabled(true)
            .has_spinner(true)
            .menu_width(px(240.0))
            .presentation(DropdownMenuSubMenuPresentation::DrillIn)
            .delay(Duration::ZERO)
            .on_open_change(|_, _, _| {})
            .child(DropdownMenuItem::new("Email"))
            .child(DropdownMenuSubMenu::new("More"));
        assert!(sub.disabled && sub.has_spinner && sub.on_open_change.is_some());
        assert_eq!(sub.menu_width, Some(px(240.0)));
        assert_eq!(sub.delay, Duration::ZERO);
        assert!(matches!(sub.entries[1], DropdownMenuEntry::SubMenu(_)));
        let menu = DropdownMenu::new("m").child(sub).on_click(|_, _, _| {});
        assert!(menu.on_click.is_some());
    }

    #[test]
    fn a_pointer_heading_for_the_flyout_is_in_its_safe_triangle() {
        let flyout = Bounds::new(
            gpui::point(px(200.0), px(100.0)),
            gpui::size(px(160.0), px(100.0)),
        );
        let apex = gpui::point(px(180.0), px(116.0));
        let at = |x: f32, y: f32| gpui::point(px(x), px(y));
        // On the way to the near edge, down to its padded corners.
        assert!(heading_for(at(195.0, 150.0), apex, flyout));
        assert!(heading_for(at(199.0, 202.0), apex, flyout));
        assert!(!heading_for(at(199.0, 206.0), apex, flyout));
        // Straight down the menu, or away from it.
        assert!(!heading_for(at(180.0, 160.0), apex, flyout));
        assert!(!heading_for(at(170.0, 116.0), apex, flyout));
        // A pointer over the flyout itself has nothing to travel toward.
        assert!(!heading_for(at(250.0, 150.0), at(250.0, 150.0), flyout));
    }

    #[test]
    fn drilled_finds_the_view_by_ordinals() {
        let cx = gpui::TestAppContext::single();
        let entries = || {
            vec![
                DropdownMenuItem::new("Edit").into(),
                DropdownMenuGroup::new()
                    .child(DropdownMenuSubMenu::new("Share").child(DropdownMenuItem::new("Email")))
                    .into(),
                DropdownMenuSubMenu::new("Move")
                    .child(DropdownMenuSubMenu::new("Project").child(DropdownMenuItem::new("Core")))
                    .into(),
            ]
        };
        cx.update(|cx| {
            crate::init(cx);
            let (rows, view) = drilled(entries(), &[], "Actions".into(), cx);
            assert_eq!(rows.len(), 3);
            assert!(view.is_none());
            let (rows, view) = drilled(entries(), &[1, 0], "Actions".into(), cx);
            assert_eq!(rows.len(), 1);
            assert_eq!(view.map(|view| view.label), Some("Project".into()));
            let (rows, _) = drilled(entries(), &[0], "Actions".into(), cx);
            assert!(matches!(&rows[0], DropdownMenuEntry::Item(item) if item.label == "Email"));
        });
    }

    fn stops(labels: &[&str]) -> Vec<RowStop> {
        let cx = gpui::TestAppContext::single();
        labels
            .iter()
            .map(|label| {
                RowStop::new(
                    cx.update(|cx| cx.focus_handle()),
                    SharedString::from(*label),
                )
            })
            .collect()
    }

    #[test]
    fn typeahead_finds_the_next_row_by_label() {
        let rows = stops(&["Archive", "Assign", "Block", "Archive all"]);
        let state = MenuState::default();
        assert_eq!(typeahead(&rows, None, &state, "a"), Some(0));
        // The same character again moves on to the next row starting with it.
        assert_eq!(typeahead(&rows, Some(0), &state, "a"), Some(1));
        let state = MenuState::default();
        assert_eq!(typeahead(&rows, Some(0), &state, "b"), Some(2));
        // A longer search may match the focused row and goes on from it.
        let state = MenuState::default();
        assert_eq!(typeahead(&rows, Some(1), &state, "a"), Some(3));
        assert_eq!(typeahead(&rows, Some(3), &state, "r"), Some(3));
        let state = MenuState::default();
        assert_eq!(typeahead(&rows, Some(0), &state, "z"), None);
    }
}
