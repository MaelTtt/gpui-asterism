//! The app's menus as a bar in the window.
//!
//! Astryx has no menu bar: a web page has the browser's. GPUI hands an
//! app's menus ([`App::set_menus`]) to macOS and only stores them
//! elsewhere, so this draws them there, each as a [`DropdownMenu`].

use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
    sync::Arc,
};

use gpui::{
    Action, AnyElement, App, ClickEvent, ElementId, FocusHandle, Global, InteractiveElement as _,
    IntoElement, KeyBinding, Keystroke, MouseButton, OwnedMenu, OwnedMenuItem, ParentElement as _,
    Refineable as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, WindowId, actions,
    base::{A11yDisabledExt as _, TestSupportExt as _},
    prelude::FluentBuilder as _,
    px,
};

use super::{
    DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuDivider, DropdownMenuEntry,
    DropdownMenuItem, DropdownMenuSubMenu, ElementSize, Kbd, wrapped_text::exact_line,
};
use crate::{
    AsterismStyled as _,
    mirror::{self, div},
    theme::{ActiveTheme as _, ColorExt as _},
};

actions!(
    asterism_menu_bar,
    [
        /// Opens the active window's [`MenuBar`] on its first menu, or
        /// closes it (F10).
        ToggleMenuBar
    ]
);

/// Binds F10, which opens the menu bar from anywhere in the window.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("f10", ToggleMenuBar, None)]);
    cx.on_action(|_: &ToggleMenuBar, cx| {
        let bar = cx.active_window().and_then(|window| {
            let bars = cx.try_global::<Bars>()?;
            Some((window, bars.in_window(window.window_id())?))
        });
        // Without a bar the key stays the app's.
        let Some((window, bar)) = bar else {
            cx.propagate();
            return;
        };
        cx.defer(move |cx| {
            window
                .update(cx, |_, window, cx| {
                    let first = bar.menus.borrow().iter().position(|enabled| *enabled);
                    let next = first.filter(|_| bar.open.get().is_none());
                    bar.show(next, true, window, cx);
                })
                .ok();
        });
    });
}

/// The bars shown, for a key to find the active window's.
#[derive(Default)]
struct Bars(Vec<(WindowId, Weak<Bar>)>);

impl Global for Bars {}

impl Bars {
    fn in_window(&self, window: WindowId) -> Option<Rc<Bar>> {
        self.0
            .iter()
            .filter(|(id, _)| *id == window)
            .find_map(|(_, bar)| bar.upgrade())
    }
}

/// A menu bar's state across frames.
#[derive(Default)]
struct Bar {
    /// The open menu.
    open: Cell<Option<usize>>,
    /// Whether a key opened it, which starts on its first row.
    by_key: Cell<bool>,
    /// What had focus as the bar was entered: the actions run there.
    context: RefCell<Option<FocusHandle>>,
    /// Which menus can open.
    menus: RefCell<Vec<bool>>,
}

impl Bar {
    fn show(&self, next: Option<usize>, by_key: bool, window: &mut Window, cx: &mut App) {
        match (self.open.get(), next) {
            (before, next) if before == next => return,
            // A press has moved focus into the menu by now; `pressed` kept it.
            (None, _) if by_key => *self.context.borrow_mut() = window.focused(cx),
            (None, _) => {}
            // The menu closing then has no focus to give back, and the one
            // opening finds what to give it back to.
            (Some(_), Some(_)) => self.focus_context(window, cx),
            (Some(_), None) => {}
        }
        self.open.set(next);
        self.by_key.set(by_key);
        window.refresh();
    }

    /// Notes what has focus as a press on the closed bar arrives.
    fn pressed(&self, window: &Window, cx: &App) {
        if self.open.get().is_none() {
            *self.context.borrow_mut() = window.focused(cx);
        }
    }

    fn focus_context(&self, window: &mut Window, cx: &mut App) {
        let context = self.context.borrow().clone();
        match context {
            Some(context) => window.focus(&context, cx),
            None => window.blur(cx),
        }
    }

    /// Opens the next menu, or the one before, wrapping and passing over
    /// disabled ones.
    fn step(&self, forward: bool, window: &mut Window, cx: &mut App) {
        let Some(open) = self.open.get() else {
            return;
        };
        let next = stepped(&self.menus.borrow(), open, forward);
        self.show(Some(next), true, window, cx);
    }

    /// Runs `action` where focus was before the menus.
    fn run(&self, action: &dyn Action, window: &mut Window, cx: &mut App) {
        self.focus_context(window, cx);
        window.dispatch_action(action.boxed_clone(), cx);
    }

    fn is_available(&self, action: &dyn Action, window: &Window, cx: &App) -> bool {
        match &*self.context.borrow() {
            Some(context) => window.is_action_available_in(action, context, cx),
            None => window.is_action_available(action, cx),
        }
    }

    fn binding(&self, action: &dyn Action, window: &Window) -> Option<KeyBinding> {
        match &*self.context.borrow() {
            Some(context) => window.highest_precedence_binding_for_action_in(action, context),
            None => window.highest_precedence_binding_for_action(action),
        }
    }
}

fn stepped(enabled: &[bool], from: usize, forward: bool) -> usize {
    let count = enabled.len();
    let step = if forward { 1 } else { count.max(1) - 1 };
    (1..count)
        .map(|n| (from + n * step) % count)
        .find(|i| enabled[*i])
        .unwrap_or(from)
}

/// The app's menus in a bar, on Linux and Windows. macOS shows them at the
/// top of the screen, and there this draws nothing.
///
/// Set them once with [`App::set_menus`], and again to change a check mark;
/// the bar follows. A row runs its action where focus was before the menu
/// opened, shows the action's shortcut, and is disabled while nothing there
/// handles the action, as on macOS.
///
/// F10 opens the first menu ([`ToggleMenuBar`]; bind it to another key as any
/// action). Left and Right go from menu to menu, as the pointer does once one
/// is open; in a menu the keys are [`DropdownMenu`]'s.
///
/// ```no_run
/// # use gpui_asterism::*;
/// actions!(app, [Open, Quit]);
///
/// # fn setup(cx: &mut App) {
/// cx.on_action(|_: &Quit, cx| cx.quit());
/// cx.bind_keys([shortcut("mod+q", Quit, cx)]);
/// cx.set_menus([Menu::new("File").items([
///     MenuItem::action("Open…", Open),
///     MenuItem::separator(),
///     MenuItem::action("Quit", Quit),
/// ])]);
/// # }
///
/// TitleBar::new("title-bar").child(MenuBar::new("menu-bar"));
/// ```
#[derive(IntoElement)]
pub struct MenuBar {
    id: ElementId,
    style: StyleRefinement,
}

impl MenuBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for MenuBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for MenuBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let menus = if cfg!(target_os = "macos") {
            Vec::new()
        } else {
            cx.get_menus().unwrap_or_default()
        };
        if menus.is_empty() {
            return div().into_any_element();
        }
        let id = self.id;
        let state = window.use_keyed_state(
            ElementId::NamedChild(Arc::new(id.clone()), "state".into()),
            cx,
            |window, cx| {
                let bar = Rc::new(Bar::default());
                let id = window.window_handle().window_id();
                let bars = cx.default_global::<Bars>();
                bars.0.retain(|(_, bar)| bar.strong_count() > 0);
                bars.0.push((id, Rc::downgrade(&bar)));
                bar
            },
        );
        let bar = state.read(cx).clone();
        *bar.menus.borrow_mut() = menus
            .iter()
            .map(|menu| !menu.disabled && !menu.items.is_empty())
            .collect();
        if bar.open.get().is_some_and(|open| open >= menus.len()) {
            bar.open.set(None);
        }
        let (back, forth, pressed) = (bar.clone(), bar.clone(), bar.clone());
        let gap = cx.tokens().space.s0_5;
        let menus: Vec<_> = menus
            .into_iter()
            .enumerate()
            .map(|(i, menu)| top_menu(&id, i, menu, &bar, window, cx))
            .collect();
        div()
            .id(id)
            .role(Role::MenuBar)
            .capture_any_mouse_down(move |_, window, cx| pressed.pressed(window, cx))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(gap))
            .map(|this| {
                mirror::on_start_arrow(this, move |window, cx| back.step(false, window, cx))
            })
            .map(|this| mirror::on_end_arrow(this, move |window, cx| forth.step(true, window, cx)))
            .children(menus)
            .map(|mut this| {
                this.style().refine(&self.style);
                this
            })
            .into_any_element()
    }
}

fn top_menu(
    id: &ElementId,
    i: usize,
    menu: OwnedMenu,
    bar: &Rc<Bar>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let named =
        |name: &str| ElementId::NamedChild(Arc::new(id.clone()), format!("{name}-{i}").into());
    let enabled = bar.menus.borrow()[i];
    let open = bar.open.get() == Some(i);
    let entries = if open {
        entries(menu.items, bar, window, cx)
    } else {
        Vec::new()
    };
    let (hovered, clicked, asked) = (bar.clone(), bar.clone(), bar.clone());
    let t = cx.tokens();
    let c = &t.color;
    let (hover, pressed) = (c.overlay_hover.hsla(), c.overlay_pressed.hsla());
    let trigger = div()
        .id(named("name"))
        .test_support()
        .role(Role::MenuItem)
        .aria_label(menu.name.clone())
        .aria_expanded(open)
        .flex()
        .items_center()
        .h(px(t.space.s6))
        .px(px(t.space.s2))
        .rounded(px(t.radius.inner))
        .font_stack(cx.theme().body_font())
        .type_style(&t.text.body)
        .text_color(c.text_primary.hsla())
        .map(|this| {
            if !enabled {
                return this.opacity(0.5);
            }
            this.when(open, |this| this.bg(pressed))
                .when(!open, |this| this.hover(move |style| style.bg(hover)))
                // Focus stays where the menu's actions go.
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_hover(move |inside, window, cx| {
                    if *inside && hovered.open.get().is_some() {
                        hovered.show(Some(i), false, window, cx);
                    }
                })
                // The press already opened it; this is a screen reader's.
                .on_click(move |event, window, cx| {
                    if !matches!(event, ClickEvent::Mouse(_)) {
                        let next = (clicked.open.get() != Some(i)).then_some(i);
                        clicked.show(next, true, window, cx);
                    }
                })
        })
        .child(exact_line(menu.name.clone()))
        .a11y_disabled(!enabled);
    if !enabled {
        return trigger.into_any_element();
    }
    DropdownMenu::new(named("menu"))
        .trigger(trigger)
        .menu_label(menu.name)
        .row_size(ElementSize::Sm)
        .first_row_on_open(bar.by_key.get())
        .open(open)
        .on_open_change(move |next, window, cx| {
            // A menu another one replaced no longer speaks for the bar.
            if *next || asked.open.get() == Some(i) {
                asked.show(next.then_some(i), false, window, cx);
            }
        })
        .children(entries)
        .into_any_element()
}

/// The rows of a menu's items. GPUI's system menus are macOS's alone, and a
/// rule they leave at an end or beside another goes with them.
fn entries(
    items: Vec<OwnedMenuItem>,
    bar: &Rc<Bar>,
    window: &Window,
    cx: &App,
) -> Vec<DropdownMenuEntry> {
    let mut rows: Vec<DropdownMenuEntry> = Vec::new();
    for item in items {
        match item {
            OwnedMenuItem::Separator => {
                if !matches!(rows.last(), None | Some(DropdownMenuEntry::Divider)) {
                    rows.push(DropdownMenuDivider::new().into());
                }
            }
            OwnedMenuItem::SystemMenu(_) => {}
            OwnedMenuItem::Submenu(menu) => {
                let nested = entries(menu.items, bar, window, cx);
                rows.push(
                    DropdownMenuSubMenu::new(menu.name)
                        .disabled(menu.disabled || nested.is_empty())
                        .children(nested)
                        .into(),
                );
            }
            OwnedMenuItem::Action {
                name,
                action,
                checked,
                disabled,
                ..
            } => {
                let disabled = disabled || !bar.is_available(&*action, window, cx);
                let shortcut = bar
                    .binding(&*action, window)
                    .map(|binding| shortcut(&binding, cx));
                let bar = bar.clone();
                rows.push(if checked {
                    DropdownMenuCheckboxItem::new(name)
                        .checked(true)
                        .close_on_select(true)
                        .disabled(disabled)
                        .when_some(shortcut, DropdownMenuCheckboxItem::end_content)
                        .on_change(move |_, window, cx| bar.run(&*action, window, cx))
                        .into()
                } else {
                    DropdownMenuItem::new(name)
                        .disabled(disabled)
                        .when_some(shortcut, DropdownMenuItem::end_content)
                        .on_click(move |_, window, cx| bar.run(&*action, window, cx))
                        .into()
                });
            }
        }
    }
    if matches!(rows.last(), Some(DropdownMenuEntry::Divider)) {
        rows.pop();
    }
    rows
}

/// A binding's keys, one [`Kbd`] for each stroke of a sequence.
fn shortcut(binding: &KeyBinding, cx: &App) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_none()
        .gap(px(cx.tokens().space.s2))
        .children(
            binding
                .keystrokes()
                .iter()
                .map(|stroke| Kbd::new(keys(stroke.inner()))),
        )
}

/// A keystroke as [`Kbd`] writes shortcuts.
fn keys(stroke: &Keystroke) -> SharedString {
    let held = &stroke.modifiers;
    let key = match stroke.key.as_str() {
        "+" => "plus",
        key => key,
    };
    [
        (held.control, "ctrl"),
        (held.alt, "alt"),
        (held.shift, "shift"),
        (held.platform, "meta"),
    ]
    .into_iter()
    .filter_map(|(held, name)| held.then_some(name))
    .chain([key])
    .collect::<Vec<_>>()
    .join("+")
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_bar_builder() {
        let bar = MenuBar::new("bar").px_2();
        assert_eq!(bar.id, "bar".into());
        assert!(bar.style.padding.left.is_some());
    }

    #[test]
    fn arrows_wrap_and_pass_over_disabled_menus() {
        let enabled = [true, false, true, true];
        assert_eq!(stepped(&enabled, 0, true), 2);
        assert_eq!(stepped(&enabled, 3, true), 0);
        assert_eq!(stepped(&enabled, 0, false), 3);
        assert_eq!(stepped(&enabled, 2, false), 0);
        assert_eq!(stepped(&[true], 0, true), 0);
        assert_eq!(stepped(&[true], 0, false), 0);
    }

    #[test]
    fn keystrokes_read_as_shortcuts() {
        let keys = |stroke: &'static str| keys(&Keystroke::parse(stroke).expect("a keystroke"));
        assert_eq!(keys("ctrl-shift-k"), "ctrl+shift+k");
        assert_eq!(keys("alt-f4"), "alt+f4");
        assert_eq!(keys("ctrl-+"), "ctrl+plus");
        assert_eq!(keys("ctrl--"), "ctrl+-");
    }
}
