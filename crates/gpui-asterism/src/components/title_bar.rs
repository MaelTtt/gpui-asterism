//! A window's title bar, drawn by the app.
//!
//! Astryx has no title bar: a web page has none. Every system lets an app
//! draw its own, and some Linux desktops (GNOME on Wayland) draw nothing at
//! all around a window whose app does not. The bar then draws the window's
//! buttons and its edge, and lets the pointer move and resize it.

use std::{cell::Cell, rc::Rc, sync::Arc};

use asterism_tokens::{Icon, IconPaint, StrokeCap, StrokeJoin};
use gpui::{
    AnyElement, App, ClickEvent, Context, CursorStyle, Decorations, ElementId, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, Refineable as _, RenderOnce, ResizeEdge, Role,
    SharedString, Size, StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription,
    Tiling, TitlebarOptions, Window, WindowButton, WindowButtonLayout, WindowControlArea,
    WindowControls, WindowDecorations, WindowOptions, anchored,
    base::{TestSupportExt as _, TextSelection},
    deferred, point,
    prelude::FluentBuilder as _,
    px,
};

use super::{Text, TextWeight, icon::current_color_icon};
use crate::{
    i18n::translate,
    mirror::div,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The bar's height, a medium control with a step of room.
const HEIGHT: f32 = 40.0;

/// The room macOS's close, minimize and zoom buttons take.
const TRAFFIC_LIGHTS: f32 = 78.0;

/// Where macOS puts its buttons, 14px tall, to center them in the bar.
const TRAFFIC_LIGHTS_AT: f32 = (HEIGHT - 14.0) / 2.0;

const BUTTON_ICON: f32 = 16.0;

/// How far inside the window's edge the pointer resizes it, and how far from
/// a corner it resizes both ways.
const EDGE: f32 = 4.0;
const CORNER: f32 = 12.0;

const MACOS: bool = cfg!(target_os = "macos");
const WINDOWS: bool = cfg!(target_os = "windows");
const UNIX: bool = cfg!(any(target_os = "linux", target_os = "freebsd"));

type CloseHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A title bar the app draws: its title, menus and controls in one row.
///
/// Open the window with [`TitleBar::window_options`], and put the bar first in
/// the window's view. Dragging the bar moves the window and double-clicking it
/// maximizes the window, as with the system's own.
///
/// - On Windows and Linux the bar ends with the window's buttons. On Linux
///   the desktop's `button-layout` setting says which ones and at which side:
///   GNOME's own default is Close alone. Minimize and Maximize are also left
///   out where the compositor does not support them.
/// - On macOS it leaves room for the system's buttons.
/// - On Linux it also draws a line around the window and lets the pointer
///   resize it from its edges.
/// - Where a Linux desktop insists on its own title bar, this one shows only
///   its content, and nothing if it has none.
///
/// ```no_run
/// # use gpui_asterism::*;
/// struct Notes;
///
/// impl Render for Notes {
///     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
///         div()
///             .size_full()
///             .flex()
///             .flex_col()
///             .asterism_page(cx)
///             .child(
///                 TitleBar::new("title-bar")
///                     .title("Notes")
///                     .child(MenuBar::new("menu-bar")),
///             )
///             .child(Text::new("The window's content"))
///     }
/// }
///
/// # fn open(cx: &mut App) {
/// let options = TitleBar::window_options("Notes");
/// gpui_asterism::open_window(options, cx, |_, cx| cx.new(|_| Notes)).detach_and_log_err(cx);
/// # }
/// ```
#[derive(IntoElement)]
pub struct TitleBar {
    id: ElementId,
    title: Option<SharedString>,
    children: Vec<AnyElement>,
    end_content: Option<AnyElement>,
    on_close: Option<CloseHandler>,
    style: StyleRefinement,
}

impl TitleBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            title: None,
            children: Vec::new(),
            end_content: None,
            on_close: None,
            style: StyleRefinement::default(),
        }
    }

    /// Options for a window that draws this bar in place of the system's.
    /// `title` names the window in the taskbar and the window switcher.
    #[must_use]
    pub fn window_options(title: impl Into<SharedString>) -> WindowOptions {
        WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some(title.into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(TRAFFIC_LIGHTS_AT), px(TRAFFIC_LIGHTS_AT))),
            }),
            app_owns_titlebar_drag: true,
            window_decorations: Some(WindowDecorations::Client),
            ..WindowOptions::default()
        }
    }

    /// The text centered in the room the bar's content leaves.
    #[must_use]
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Content at the bar's end, before the window's buttons.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    /// Runs in place of closing the window when the bar's own close button is
    /// pressed, on Linux: to ask about unsaved work, say. Elsewhere the
    /// system closes the window, and asks what
    /// [`Window::on_window_should_close`] was given.
    #[must_use]
    pub fn on_close(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }
}

impl ParentElement for TitleBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for TitleBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A press on the bar that its content did not take.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Press {
    #[default]
    None,
    /// Moves the window once the pointer does.
    Single,
    /// Maximizes the window as it is released.
    Double,
}

struct BarState {
    press: Rc<Cell<Press>>,
    /// Redraws the bar when the desktop's button order changes.
    _button_layout: Subscription,
}

impl BarState {
    fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        Self {
            press: Rc::default(),
            _button_layout: cx.observe_button_layout_changed(window, |_, window, _| {
                window.refresh();
            }),
        }
    }
}

impl RenderOnce for TitleBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let state = window.use_keyed_state(
            ElementId::NamedChild(Arc::new(id.clone()), "state".into()),
            cx,
            BarState::new,
        );
        let press = state.read(cx).press.clone();
        let tiling = match window.window_decorations() {
            Decorations::Client { tiling } if UNIX => Some(tiling),
            _ => None,
        };
        // The system's bar already says and does what this one would.
        let framed = UNIX && tiling.is_none();
        if framed && self.children.is_empty() && self.end_content.is_none() {
            return div().into_any_element();
        }
        let controls = window.window_controls();
        let (left, right) = if MACOS || framed {
            (Vec::new(), Vec::new())
        } else {
            let layout = button_layout(cx);
            (
                supported(layout.left, controls),
                supported(layout.right, controls),
            )
        };
        let t = cx.tokens();
        let c = &t.color;
        let (background, line, text) = (
            c.background_body.hsla(),
            c.border.hsla(),
            c.text_primary.hsla(),
        );
        let (room, gap) = (px(t.space.s2), px(t.space.s2));
        let start = if MACOS || !left.is_empty() {
            room
        } else {
            px(t.space.s4)
        };
        let edge = c.border_emphasized.hsla();
        let buttons = |buttons: Vec<WindowButton>, window: &Window, cx: &App| {
            gpui::div().flex().flex_none().h_full().children(
                buttons
                    .into_iter()
                    .map(|button| window_button(&id, button, self.on_close.clone(), window, cx)),
            )
        };
        let (left, right) = (buttons(left, window, cx), buttons(right, window, cx));
        let title = self.title.filter(|_| !framed);
        let content = div()
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .items_center()
            .gap(gap)
            // A menu keeps `--spacing-4` from the window's edge, so one lines
            // up with its name in a bar that starts there.
            .pl(start)
            .pr(room)
            .children(self.children)
            .child(div().flex().flex_1().min_w_0().justify_center().children(
                title.map(|title| Text::new(title).weight(TextWeight::Medium).max_lines(1)),
            ))
            .children(self.end_content);
        let (down, moved, up) = (press.clone(), press.clone(), press);
        // The window's buttons keep their side whatever the direction, so the
        // bar is GPUI's own box rather than a mirrored one.
        gpui::div()
            .id(id.clone())
            .flex()
            .flex_none()
            .w_full()
            .h(px(HEIGHT))
            .bg(background)
            .text_color(text)
            .border_b_1()
            .border_color(line)
            .when(MACOS && !window.is_fullscreen(), |this| {
                this.pl(px(TRAFFIC_LIGHTS))
            })
            .map(|mut this| {
                this.style().refine(&self.style);
                this
            })
            .on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, window, _| {
                    down.set(match event.click_count {
                        _ if window.default_prevented() => Press::None,
                        2 => Press::Double,
                        _ => Press::Single,
                    });
                },
            )
            .on_mouse_move(move |event: &MouseMoveEvent, window, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    moved.set(Press::None);
                } else if moved.take() != Press::None {
                    TextSelection::end(window, cx);
                    cx.stop_active_drag(window);
                    window.start_window_move();
                }
            })
            .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, window, _| {
                if up.take() == Press::Double {
                    if MACOS {
                        window.titlebar_double_click();
                    } else if UNIX && window.is_resizable() {
                        window.zoom_window();
                    }
                }
            })
            .when(tiling.is_some() && controls.window_menu, |this| {
                this.on_mouse_down(MouseButton::Right, |event: &MouseDownEvent, window, _| {
                    window.show_window_menu(event.position);
                })
            })
            .child(left)
            .child(
                gpui::div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag)
                    .child(content),
            )
            .child(right)
            .children(tiling.map(|tiling| {
                let tiling = if window.is_maximized() || window.is_fullscreen() {
                    Tiling::tiled()
                } else {
                    tiling
                };
                window_edge(tiling, edge, window)
            }))
            .into_any_element()
    }
}

/// Which buttons the bar draws at each side.
fn button_layout(_cx: &App) -> WindowButtonLayout {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    if let Some(layout) = _cx.button_layout() {
        return layout;
    }
    WindowButtonLayout {
        left: [None; 3],
        right: [
            Some(WindowButton::Minimize),
            Some(WindowButton::Maximize),
            Some(WindowButton::Close),
        ],
    }
}

fn supported(buttons: [Option<WindowButton>; 3], controls: WindowControls) -> Vec<WindowButton> {
    buttons
        .into_iter()
        .flatten()
        .filter(|button| match button {
            WindowButton::Minimize => controls.minimize,
            WindowButton::Maximize => controls.maximize,
            WindowButton::Close => true,
        })
        .collect()
}

const fn lines(paths: &'static [&'static str]) -> Icon {
    Icon {
        view_box: 16.0,
        paint: IconPaint::Stroke {
            width: 1.0,
            cap: StrokeCap::Butt,
            join: StrokeJoin::Miter,
        },
        paths,
    }
}

static MINIMIZE: Icon = lines(&["M3.5 8.5L12.5 8.5"]);
static MAXIMIZE: Icon = lines(&["M3.5 3.5L12.5 3.5L12.5 12.5L3.5 12.5Z"]);
static RESTORE: Icon = lines(&[
    "M3.5 5.5L10.5 5.5L10.5 12.5L3.5 12.5Z",
    "M5.5 5.5L5.5 3.5L12.5 3.5L12.5 10.5L10.5 10.5",
]);
static CLOSE: Icon = lines(&["M3.5 3.5L12.5 12.5", "M12.5 3.5L3.5 12.5"]);

fn window_button(
    bar: &ElementId,
    button: WindowButton,
    on_close: Option<CloseHandler>,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let maximized = window.is_maximized();
    let (icon, name, area) = match button {
        WindowButton::Minimize => (&MINIMIZE, "minimize", WindowControlArea::Min),
        WindowButton::Maximize if maximized => (&RESTORE, "restore", WindowControlArea::Max),
        WindowButton::Maximize => (&MAXIMIZE, "maximize", WindowControlArea::Max),
        WindowButton::Close => (&CLOSE, "close", WindowControlArea::Close),
    };
    let t = cx.tokens();
    let c = &t.color;
    let closes = button == WindowButton::Close;
    let (fill, text) = if closes {
        (c.error.hsla(), c.on_error.hsla())
    } else {
        (c.overlay_hover.hsla(), c.text_primary.hsla())
    };
    gpui::div()
        .id(ElementId::NamedChild(
            Arc::new(bar.clone()),
            button.id().into(),
        ))
        .test_support()
        .role(Role::Button)
        .aria_label(translate(cx, &format!("@asterism.titleBar.{name}"), &[]))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h_full()
        .w(px(HEIGHT + t.space.s1))
        .hover(move |style| style.bg(fill).text_color(text))
        .when(WINDOWS, |this| this.window_control_area(area))
        // Neither moves the window nor takes focus from its content.
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(move |event, window, cx| {
            // Windows acts on a pointer's click of the area itself.
            if WINDOWS && matches!(event, ClickEvent::Mouse(_)) {
                return;
            }
            match button {
                WindowButton::Minimize => window.minimize_window(),
                WindowButton::Maximize => window.zoom_window(),
                WindowButton::Close => match &on_close {
                    Some(on_close) => on_close(window, cx),
                    None => window.remove_window(),
                },
            }
        })
        .child(current_color_icon(icon, BUTTON_ICON, 0.0))
}

/// A line around the window and the strips along it that resize it, on the
/// sides not `tiling` against another window or the screen.
fn window_edge(tiling: Tiling, line: Hsla, window: &Window) -> impl IntoElement + use<> {
    let size = window.viewport_size();
    let strips = if window.is_resizable() {
        resize_strips(size, tiling)
    } else {
        Vec::new()
    };
    deferred(
        anchored().position(point(px(0.0), px(0.0))).child(
            gpui::div()
                .relative()
                .w(size.width)
                .h(size.height)
                .border_color(line)
                .when(!tiling.top, |this| this.border_t_1())
                .when(!tiling.bottom, |this| this.border_b_1())
                .when(!tiling.left, |this| this.border_l_1())
                .when(!tiling.right, |this| this.border_r_1())
                .children(strips.into_iter().map(|(edge, [x, y, w, h])| {
                    gpui::div()
                        .absolute()
                        .left(x)
                        .top(y)
                        .w(w)
                        .h(h)
                        .occlude()
                        .cursor(cursor(edge))
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            TextSelection::end(window, cx);
                            window.start_window_resize(edge);
                        })
                })),
        ),
    )
    // Above dialogs too: they are the app's, the edge is the window's.
    .with_priority(usize::MAX)
}

/// Each strip's edge and its place, `[x, y, width, height]`, corners last to
/// lie over the sides.
fn resize_strips(size: Size<Pixels>, tiling: Tiling) -> Vec<(ResizeEdge, [Pixels; 4])> {
    let (edge, corner) = (px(EDGE), px(CORNER));
    let (width, height) = (size.width, size.height);
    let (right, bottom) = (width - edge, height - edge);
    let (far_x, far_y) = (width - corner, height - corner);
    let zero = px(0.0);
    let (top, left) = (!tiling.top, !tiling.left);
    let (down, over) = (!tiling.bottom, !tiling.right);
    [
        (top, ResizeEdge::Top, [zero, zero, width, edge]),
        (down, ResizeEdge::Bottom, [zero, bottom, width, edge]),
        (left, ResizeEdge::Left, [zero, zero, edge, height]),
        (over, ResizeEdge::Right, [right, zero, edge, height]),
        // Two strips a corner, so it does not cover what is inside it.
        (top && left, ResizeEdge::TopLeft, [zero, zero, corner, edge]),
        (top && left, ResizeEdge::TopLeft, [zero, zero, edge, corner]),
        (
            top && over,
            ResizeEdge::TopRight,
            [far_x, zero, corner, edge],
        ),
        (
            top && over,
            ResizeEdge::TopRight,
            [right, zero, edge, corner],
        ),
        (
            down && left,
            ResizeEdge::BottomLeft,
            [zero, bottom, corner, edge],
        ),
        (
            down && left,
            ResizeEdge::BottomLeft,
            [zero, far_y, edge, corner],
        ),
        (
            down && over,
            ResizeEdge::BottomRight,
            [far_x, bottom, corner, edge],
        ),
        (
            down && over,
            ResizeEdge::BottomRight,
            [right, far_y, edge, corner],
        ),
    ]
    .into_iter()
    .filter_map(|(free, edge, at)| free.then_some((edge, at)))
    .collect()
}

fn cursor(edge: ResizeEdge) -> CursorStyle {
    match edge {
        ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
        ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_bar_builder() {
        let bar = TitleBar::new("bar")
            .title("Notes")
            .end_content(Text::new("Saved"))
            .on_close(|_, _, _| {})
            .child(Text::new("Menus"))
            .h_12();
        assert_eq!(bar.title.as_deref(), Some("Notes"));
        assert_eq!(bar.children.len(), 1);
        assert!(bar.end_content.is_some() && bar.on_close.is_some());
        assert!(bar.style.size.height.is_some());
    }

    #[test]
    fn windows_open_without_the_systems_bar() {
        let options = TitleBar::window_options("Notes");
        let bar = options.titlebar.expect("a title bar");
        assert_eq!(bar.title.as_deref(), Some("Notes"));
        assert!(bar.appears_transparent && options.app_owns_titlebar_drag);
        assert_eq!(options.window_decorations, Some(WindowDecorations::Client));
    }

    #[test]
    fn only_supported_buttons_show() {
        let all = [
            Some(WindowButton::Close),
            Some(WindowButton::Minimize),
            Some(WindowButton::Maximize),
        ];
        let controls = WindowControls {
            minimize: false,
            ..WindowControls::default()
        };
        assert_eq!(
            supported(all, controls),
            [WindowButton::Close, WindowButton::Maximize]
        );
    }

    #[test]
    fn only_free_edges_resize() {
        let size = gpui::size(px(400.0), px(300.0));
        assert_eq!(resize_strips(size, Tiling::default()).len(), 12);
        assert!(resize_strips(size, Tiling::tiled()).is_empty());
        let left_half = Tiling {
            right: false,
            ..Tiling::tiled()
        };
        assert_eq!(
            resize_strips(size, left_half),
            [(ResizeEdge::Right, [px(396.0), px(0.0), px(4.0), px(300.0)])]
        );
    }
}
