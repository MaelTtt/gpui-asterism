//! Astryx's `Toast`, `ToastViewport` and `useToast`: brief notifications
//! stacked at a corner of the window.

use std::{cell::Cell, collections::HashMap, rc::Rc, sync::Arc, time::Duration, time::Instant};

use asterism_tokens::{Color, Component, Mode, Tokens};
use gpui::{
    Anchor, AnyElement, AnyWindowHandle, App, BorrowAppContext as _, Context, ElementId,
    FocusHandle, Global, InteractiveElement as _, IntoElement, KeystrokeEvent, MouseButton,
    ParentElement, Pixels, Refineable as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription, Task, Window, WindowId,
    anchored,
    base::{
        LayoutDirection, TOP_PRIORITY,
        motion::{Presence, PresencePhase, Transition},
    },
    deferred, point,
    prelude::FluentBuilder as _,
    px,
};

use crate::{
    aria::Aria as _,
    mirror::{div, layered},
};

use super::{
    Button, ButtonVariant, ElementSize, MediaTheme, MediaThemeMode, drop_shadows,
    icon::{Glyph, current_color_icon},
    padding_box,
    search_list::plain_text,
    wrapped_text::{read_content, wrapped_content},
};
use crate::{
    AsterismStyled as _,
    components::{AstryxValue as _, astryx_values},
    i18n::translate,
    scope::{scope, scope_with_color, scoped_tokens, with_text_primary},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// The card's width (`width: 400` in Astryx's `Toast.tsx`), capped by
/// the room it has.
const WIDTH: f32 = 400.0;
/// The close button's icon, Astryx Icon's `sm` size (1rem).
const CLOSE_ICON_SIZE: f32 = 16.0;
/// How long a toast shows by default (`autoHideDuration`).
const DEFAULT_DURATION: Duration = Duration::from_millis(5000);
/// The least time a paused toast keeps when it resumes, as Astryx's
/// `Math.max(remaining - elapsed, 1000)`.
const MIN_REMAINING: Duration = Duration::from_millis(1000);
/// The meaning of a [`Toast`], which sets its color.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToastType {
    /// The inverted surface; dismisses itself by default.
    #[default]
    Info,
    /// The error-inverted surface; stays until dismissed by default, and is
    /// announced assertively.
    Error,
}

astryx_values!(ToastType { Info => "info", Error => "error" });

/// The corner a [`ToastViewport`] stacks its toasts in. Start and end
/// follow the layout direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToastPosition {
    TopEnd,
    TopStart,
    #[default]
    BottomEnd,
    BottomStart,
}

astryx_values!(ToastPosition {
    TopEnd => "topEnd",
    TopStart => "topStart",
    BottomEnd => "bottomEnd",
    BottomStart => "bottomStart",
});

/// What [`show_toast`] does when a toast with the same
/// [`unique_id`](ToastOptions::unique_id) is still shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToastCollisionBehavior {
    /// The new toast takes the shown one's place, and its timer starts over.
    #[default]
    Overwrite,
    /// The new toast is dropped.
    Ignore,
}

astryx_values!(ToastCollisionBehavior { Overwrite => "overwrite", Ignore => "ignore" });

/// Why a toast went away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToastDismissReason {
    /// Its auto-hide timer ran out.
    Auto,
    /// Its close button, or a [`ToastHandle`] or custom content, dismissed it.
    Manual,
}

astryx_values!(ToastDismissReason { Auto => "auto", Manual => "manual" });

type DismissHandler = Rc<dyn Fn(&ToastDismissReason, &mut Window, &mut App)>;
type DismissFn = Rc<dyn Fn(&mut Window, &mut App)>;
type ContentRenderer = Box<dyn FnOnce(ToastContent, &mut Window, &mut App) -> AnyElement>;

/// What a custom layout ([`Toast::render_content`],
/// [`ToastOptions::render_content`]) gets to draw inside the card.
pub struct ToastContent {
    /// The message.
    pub body: AnyElement,
    /// The trailing content, for the layout to place.
    pub end_content: Option<AnyElement>,
    pub kind: ToastType,
    /// Whether the toast dismisses itself.
    pub auto_hide: bool,
    /// How long until it does, when [`auto_hide`](Self::auto_hide).
    pub auto_hide_duration: Duration,
    dismiss: Option<DismissFn>,
}

impl ToastContent {
    /// Dismisses the toast, with [`ToastDismissReason::Manual`]: the custom
    /// layout owns its controls, Astryx adds no close button to it.
    pub fn dismiss(&self, window: &mut Window, cx: &mut App) {
        if let Some(dismiss) = &self.dismiss {
            dismiss(window, cx);
        }
    }

    /// A cloneable callback doing [`dismiss`](Self::dismiss), for a control
    /// in the layout.
    pub fn dismiss_fn(&self) -> impl Fn(&mut Window, &mut App) + 'static {
        let dismiss = self.dismiss.clone();
        move |window, cx| {
            if let Some(dismiss) = &dismiss {
                dismiss(window, cx);
            }
        }
    }
}

/// One notification card, as Astryx's `Toast`: the message on the inverted
/// (or, for errors, the error-inverted) surface with a close button, and
/// optional trailing content such as an Undo button. Most apps show toasts
/// through [`show_toast`] and a [`ToastViewport`], which stack and dismiss
/// them; a `Toast` on its own draws one card.
///
/// Its content reads in the colors meant for its surface (a dark or light
/// [`MediaTheme`], or the page's own when they read better). With
/// [`auto_hide`](Self::auto_hide), it calls [`on_dismiss`](Self::on_dismiss)
/// with [`ToastDismissReason::Auto`] once its time runs out, holding the
/// timer while the pointer is over it, focus is inside it or the window is
/// in the background. In a [`ToastViewport`] it fades and slides in and
/// out; on its own it draws at rest.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Toast::new("saved", "Draft saved").on_dismiss(|reason, _, _| println!("{reason:?}"));
/// ```
#[derive(IntoElement)]
pub struct Toast {
    id: ElementId,
    kind: ToastType,
    body: AnyElement,
    /// The body, if it is a plain text.
    said: Option<SharedString>,
    end_content: Option<AnyElement>,
    auto_hide: Option<bool>,
    auto_hide_duration: Duration,
    on_dismiss: Option<DismissHandler>,
    render_content: Option<ContentRenderer>,
    /// Set by the viewport: the card is leaving.
    exiting: bool,
    /// Set by the viewport, which brings the card in and out: on its own a
    /// card draws at rest.
    animated: bool,
    /// Set by the viewport: the stack grows down from the top edge, so the
    /// card enters from above.
    from_top: bool,
    /// Set by the viewport: changes when an overwrite reuses this card, which
    /// starts its timer over.
    timer_key: u64,
    /// Set by the viewport: the card is announced (a live region).
    live: bool,
    /// Set by the viewport, which focuses it on F6.
    focus: Option<FocusHandle>,
    style: StyleRefinement,
}

impl Toast {
    pub fn new(id: impl Into<ElementId>, body: impl IntoElement) -> Self {
        let mut body = body.into_any_element();
        Self {
            id: id.into(),
            kind: ToastType::default(),
            said: plain_text(&mut body),
            body,
            end_content: None,
            auto_hide: None,
            auto_hide_duration: DEFAULT_DURATION,
            on_dismiss: None,
            render_content: None,
            exiting: false,
            animated: false,
            from_top: false,
            timer_key: 0,
            live: false,
            focus: None,
            style: StyleRefinement::default(),
        }
    }

    /// The toast's meaning (Astryx's `type`).
    #[must_use]
    pub fn kind(mut self, kind: ToastType) -> Self {
        self.kind = kind;
        self
    }

    /// Content at the trailing end, before the close button, such as an
    /// Undo [`Button`]. It stays centered on the message's first line.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    /// Whether the toast dismisses itself. By default an info toast does
    /// and an error toast does not.
    #[must_use]
    pub fn auto_hide(mut self, auto_hide: bool) -> Self {
        self.auto_hide = Some(auto_hide);
        self
    }

    /// How long the toast shows before it dismisses itself (5 seconds by
    /// default).
    #[must_use]
    pub fn auto_hide_duration(mut self, duration: Duration) -> Self {
        self.auto_hide_duration = duration;
        self
    }

    /// Called when the close button is clicked or the auto-hide timer runs
    /// out, with the reason.
    #[must_use]
    pub fn on_dismiss(
        mut self,
        handler: impl Fn(&ToastDismissReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    /// Replaces the card's content with a layout of your own. The card,
    /// its surface and its timer stay; the layout gets the message, the end
    /// content and a [`ToastContent::dismiss`] to call from the control
    /// that closes it. No close button is added.
    #[must_use]
    pub fn render_content(
        mut self,
        render: impl FnOnce(ToastContent, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.render_content = Some(Box::new(render));
        self
    }

    #[must_use]
    pub(crate) fn exiting(mut self, exiting: bool) -> Self {
        self.exiting = exiting;
        self
    }
}

impl Styled for Toast {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A toast's auto-hide timer, held while any of its holds is on.
struct ToastTimer {
    key: Option<u64>,
    duration: Duration,
    remaining: Duration,
    started: Option<Instant>,
    task: Option<Task<()>>,
    fired: bool,
    auto_hide: bool,
    hovered: bool,
    focused: bool,
    window_active: bool,
    on_dismiss: Option<DismissHandler>,
    focus: FocusHandle,
    _activation: Subscription,
}

impl ToastTimer {
    fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let activation = cx.observe_window_activation(window, |timer, window, cx| {
            timer.window_active = window.is_window_active();
            timer.sync(window, cx);
        });
        Self {
            key: None,
            duration: DEFAULT_DURATION,
            remaining: DEFAULT_DURATION,
            started: None,
            task: None,
            fired: false,
            auto_hide: false,
            hovered: false,
            focused: false,
            window_active: window.is_window_active(),
            on_dismiss: None,
            focus: cx.focus_handle(),
            _activation: activation,
        }
    }

    /// Takes this frame's settings: a new key or duration starts the timer
    /// over, as Astryx's effect on `autoHideDuration` and `timerKey` does.
    fn configure(
        &mut self,
        key: u64,
        auto_hide: bool,
        duration: Duration,
        focused: bool,
        on_dismiss: Option<DismissHandler>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.key != Some(key) || self.duration != duration {
            self.key = Some(key);
            self.duration = duration;
            self.remaining = duration;
            self.started = None;
            self.task = None;
            self.fired = false;
        }
        self.auto_hide = auto_hide;
        self.focused = focused;
        self.on_dismiss = on_dismiss;
        self.window_active = window.is_window_active();
        self.sync(window, cx);
    }

    fn sync(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let held = self.hovered || self.focused || !self.window_active;
        let run = self.auto_hide && !self.fired && !held;
        if run && self.task.is_none() {
            let wait = self.remaining;
            self.started = Some(cx.background_executor().now());
            self.task = Some(cx.spawn_in(window, async move |timer, cx| {
                cx.background_executor().timer(wait).await;
                let handler = timer
                    .update(cx, |timer, _| {
                        timer.task = None;
                        timer.started = None;
                        timer.fired = true;
                        timer.on_dismiss.clone()
                    })
                    .ok()
                    .flatten();
                if let Some(handler) = handler {
                    let _ = cx.update(|window, cx| handler(&ToastDismissReason::Auto, window, cx));
                }
            }));
        } else if !run && self.task.is_some() {
            self.task = None;
            if let Some(started) = self.started.take() {
                let elapsed = cx
                    .background_executor()
                    .now()
                    .saturating_duration_since(started);
                self.remaining = self.remaining.saturating_sub(elapsed).max(MIN_REMAINING);
            }
        }
    }
}

/// WCAG 2 relative luminance.
fn luminance(color: Color) -> f32 {
    let channel = |value: u8| {
        let s = f32::from(value) / 255.0;
        if s <= 0.040_45 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
}

/// The contrast of `foreground`, painted over `background`, against it.
fn contrast(foreground: Color, background: Color) -> f32 {
    let (a, b) = (
        luminance(foreground.over(background)),
        luminance(background),
    );
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The side a toast's content takes on its `fill`, as Astryx measures the
/// painted card (`pickInvertedSide`): the on-color that reads better, or the
/// page's own text when that reads at least as well as both, as on a pale
/// surface a theme calls inverted.
fn inverted_side(fill: Color, t: &Tokens) -> MediaThemeMode {
    let surface = fill.over(t.color.background_body);
    let dark = contrast(t.color.on_dark, surface);
    let light = contrast(t.color.on_light, surface);
    let own = contrast(t.color.text_primary, surface);
    if own >= dark && own >= light {
        MediaThemeMode::Off
    } else if dark >= light {
        MediaThemeMode::Dark
    } else {
        MediaThemeMode::Light
    }
}

fn child_id(id: &ElementId, name: &'static str) -> ElementId {
    ElementId::NamedChild(Arc::new(id.clone()), name.into())
}

impl RenderOnce for Toast {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let scoped = scoped_tokens(
            &base,
            Component::Toast,
            &[("type", self.kind.astryx_name())],
            cx,
        );
        let t = scoped.clone().unwrap_or(base);
        let icons = cx.theme().astryx().icons;
        let error = self.kind == ToastType::Error;
        let fill = if error {
            t.color.background_error_inverted
        } else {
            t.color.background_inverted
        };
        let side = inverted_side(fill, &t);
        // On an inverted side, the card restates `--color-text-primary` as
        // the side's `--color-on-dark` or `--color-on-light` as well as its
        // text color, so a caller's text follows the side too.
        let media = match side {
            MediaThemeMode::Dark => {
                let media = cx.theme().surface_tokens(Mode::Dark);
                with_text_primary(&media, media.color.on_dark, cx)
            }
            MediaThemeMode::Light => {
                let media = cx.theme().surface_tokens(Mode::Light);
                with_text_primary(&media, media.color.on_light, cx)
            }
            _ => t.clone(),
        };
        let auto_hide = self.auto_hide.unwrap_or(!error);
        let duration = self.auto_hide_duration;

        let timer = window.use_keyed_state(child_id(&self.id, "timer"), cx, ToastTimer::new);
        let focus = self
            .focus
            .clone()
            .unwrap_or_else(|| timer.read(cx).focus.clone());
        let focused = focus.contains_focused(window, cx);
        let on_dismiss = self.on_dismiss.clone();
        timer.update(cx, |timer, cx| {
            timer.configure(
                self.timer_key,
                auto_hide && !self.exiting,
                duration,
                focused,
                on_dismiss,
                window,
                cx,
            );
        });

        // The card fades in from its edge, and back out as it leaves, on
        // Astryx's `--duration-fast` and `--ease-standard`.
        let (fast, ease) = (t.motion.duration.fast, t.motion.ease.standard);
        let progress = if self.animated {
            Presence::new(child_id(&self.id, "presence"), !self.exiting)
                .transition(Transition::new(fast).ease(move |p| ease.ease(p)))
                .sample(window, cx)
                .progress
        } else {
            1.0
        };
        let drift = if self.from_top {
            -t.space.s2
        } else {
            t.space.s2
        };

        let dismiss: Option<DismissFn> = self.on_dismiss.clone().map(|handler| {
            Rc::new(move |window: &mut Window, cx: &mut App| {
                handler(&ToastDismissReason::Manual, window, cx);
            }) as DismissFn
        });
        // An announced card is read by its name, which a plain body gives it.
        let body = if self.live && self.said.is_some() {
            wrapped_content(self.body)
        } else {
            read_content(self.body, window, cx)
        };
        let content = match self.render_content {
            Some(render) => render(
                ToastContent {
                    body,
                    end_content: self.end_content,
                    kind: self.kind,
                    auto_hide,
                    auto_hide_duration: duration,
                    dismiss,
                },
                window,
                cx,
            ),
            None => {
                let label = translate(cx, "@astryx.toast.dismiss", &[]);
                let close = Button::new(child_id(&self.id, "close"), label)
                    .variant(ButtonVariant::Ghost)
                    .size(ElementSize::Sm)
                    .icon_only(true)
                    .child(current_color_icon(
                        Glyph::Close.of(icons),
                        CLOSE_ICON_SIZE,
                        0.0,
                    ))
                    .when_some(dismiss, |this, dismiss| {
                        this.on_click(move |_, window, cx| dismiss(window, cx))
                    });
                div()
                    .flex()
                    .items_start()
                    .gap(px(t.space.s3))
                    .w_full()
                    .child(div().flex_1().min_w_0().child(body))
                    .child(
                        // Centered on the message's first line, however
                        // the message wraps.
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(t.space.s2))
                            .h(px(t.text.body.line_height()))
                            .mr(px(-t.space.s1))
                            .children(self.end_content)
                            .child(scope(
                                scoped_tokens(&media, Component::ToastClose, &[], cx),
                                close,
                            )),
                    )
                    .into_any_element()
            }
        };

        let radius = t.radius.container;
        let corners = [radius; 4];
        let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.med)
            .into_iter()
            .partition(|shadow| shadow.inset);
        let role = if error { Role::Alert } else { Role::Status };
        let said = self.said;
        let style = self.style;
        let card = div()
            .id(self.id)
            .when(self.live, |this| {
                this.role(role)
                    .when_some(said, |this, said| this.aria_label(said))
                    .aria_live(error)
            })
            .track_focus(&focus)
            // A press on the card itself leaves focus where it is, as on
            // the web, where the card is no focus target.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_hover(
                window.listener_for(&timer, |timer, hovered: &bool, window, cx| {
                    timer.hovered = *hovered;
                    timer.sync(window, cx);
                }),
            )
            .relative()
            .top(px(drift * (1.0 - progress)))
            .when(progress < 1.0, |this| this.opacity(progress))
            .flex()
            .flex_col()
            .w(px(WIDTH))
            .max_w_full()
            .p(px(t.space.s4))
            .rounded(px(radius))
            .bg(fill.hsla())
            .text_color(t.color.text_primary.hsla())
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, corners, 0.0))
            })
            .child(MediaTheme::new(
                side,
                match side {
                    MediaThemeMode::Dark | MediaThemeMode::Light => {
                        let color = media.color.text_primary.hsla();
                        scope_with_color(media, color, content)
                    }
                    _ => content,
                },
            ))
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(0.0, corners).shadow(inset))
            })
            .map(|mut this| {
                this.style().refine(&style);
                this
            });
        scope(scoped, card)
    }
}

type ElementBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type ContentBuilder = Rc<dyn Fn(ToastContent, &mut Window, &mut App) -> AnyElement>;
type HideHandler = Rc<dyn Fn(&ToastDismissReason, &mut Window, &mut App)>;

/// A toast for [`show_toast`], as the options Astryx's `useToast` takes.
///
/// ```no_run
/// # use gpui_asterism::*;
/// # fn f(cx: &mut gpui_asterism::App) {
/// show_toast(ToastOptions::new("Conversation archived").end_content(|_, _| {
///     Button::new("undo", "Undo").size(ElementSize::Sm).into_any_element()
/// }), cx);
/// # }
/// ```
#[derive(Clone)]
pub struct ToastOptions {
    body: SharedString,
    kind: ToastType,
    auto_hide: Option<bool>,
    auto_hide_duration: Duration,
    end_content: Option<ElementBuilder>,
    render_content: Option<ContentBuilder>,
    unique_id: Option<SharedString>,
    collision_behavior: ToastCollisionBehavior,
    on_hide: Option<HideHandler>,
}

impl ToastOptions {
    pub fn new(body: impl Into<SharedString>) -> Self {
        Self {
            body: body.into(),
            kind: ToastType::default(),
            auto_hide: None,
            auto_hide_duration: DEFAULT_DURATION,
            end_content: None,
            render_content: None,
            unique_id: None,
            collision_behavior: ToastCollisionBehavior::default(),
            on_hide: None,
        }
    }

    /// The toast's meaning (Astryx's `type`).
    #[must_use]
    pub fn kind(mut self, kind: ToastType) -> Self {
        self.kind = kind;
        self
    }

    /// Whether the toast dismisses itself: by default an info toast does
    /// and an error toast does not.
    #[must_use]
    pub fn auto_hide(mut self, auto_hide: bool) -> Self {
        self.auto_hide = Some(auto_hide);
        self
    }

    /// How long the toast shows before it dismisses itself (5 seconds by
    /// default).
    #[must_use]
    pub fn auto_hide_duration(mut self, duration: Duration) -> Self {
        self.auto_hide_duration = duration;
        self
    }

    /// Builds the trailing content each frame, such as an Undo button.
    #[must_use]
    pub fn end_content(
        mut self,
        build: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.end_content = Some(Rc::new(build));
        self
    }

    /// Replaces the card's content with a layout of your own, each frame
    /// (see [`Toast::render_content`]).
    #[must_use]
    pub fn render_content(
        mut self,
        render: impl Fn(ToastContent, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.render_content = Some(Rc::new(render));
        self
    }

    /// Identifies the toast, so showing another with the same id replaces
    /// or keeps this one ([`collision_behavior`](Self::collision_behavior)).
    #[must_use]
    pub fn unique_id(mut self, id: impl Into<SharedString>) -> Self {
        self.unique_id = Some(id.into());
        self
    }

    #[must_use]
    pub fn collision_behavior(mut self, behavior: ToastCollisionBehavior) -> Self {
        self.collision_behavior = behavior;
        self
    }

    /// Called once when the toast starts to leave, with the reason, in the
    /// window that shows it. An app without a window open gets no call.
    #[must_use]
    pub fn on_hide(
        mut self,
        handler: impl Fn(&ToastDismissReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_hide = Some(Rc::new(handler));
        self
    }
}

/// A shown toast, returned by [`show_toast`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ToastHandle(u64);

impl ToastHandle {
    /// Dismisses the toast, with [`ToastDismissReason::Manual`]. Nothing
    /// happens if it has already gone.
    pub fn dismiss(self, cx: &mut App) {
        dismiss(self.0, ToastDismissReason::Manual, None, cx);
    }
}

struct ToastEntry {
    id: u64,
    /// The row it draws in: an overwrite keeps the replaced toast's.
    row: u64,
    options: ToastOptions,
    exiting: bool,
}

/// The app's toasts, oldest first, which every [`ToastViewport`] draws.
struct ToastQueue {
    entries: Vec<ToastEntry>,
    next: u64,
    max_visible: usize,
}

impl Default for ToastQueue {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            next: 0,
            max_visible: 5,
        }
    }
}

impl Global for ToastQueue {}

impl ToastQueue {
    /// The index of the first toast the viewport shows.
    fn first_visible(&self) -> usize {
        match self.max_visible {
            0 => 0,
            max => self.entries.len().saturating_sub(max),
        }
    }
}

/// Shows a toast in the app's [`ToastViewport`], as the function Astryx's
/// `useToast` returns. A toast with the [`unique_id`](ToastOptions::unique_id)
/// of one still shown replaces it in place or is dropped, as its
/// [`collision_behavior`](ToastOptions::collision_behavior) says.
pub fn show_toast(options: ToastOptions, cx: &mut App) -> ToastHandle {
    let queue = cx.default_global::<ToastQueue>();
    queue.next += 1;
    let id = queue.next;
    let namesake = options.unique_id.as_ref().and_then(|unique| {
        queue
            .entries
            .iter()
            .position(|entry| entry.options.unique_id.as_ref() == Some(unique))
    });
    match (namesake, options.collision_behavior) {
        (Some(_), ToastCollisionBehavior::Ignore) => return ToastHandle(id),
        (Some(index), ToastCollisionBehavior::Overwrite) => {
            let entry = &mut queue.entries[index];
            // A leaving namesake's place goes to a new row, which enters.
            let row = if entry.exiting { id } else { entry.row };
            *entry = ToastEntry {
                id,
                row,
                options,
                exiting: false,
            };
        }
        (None, _) => {
            queue.entries.push(ToastEntry {
                id,
                row: id,
                options,
                exiting: false,
            });
            // A leaving toast pushed out of view cannot finish leaving on
            // screen; it goes now.
            let first = queue.first_visible();
            let mut index = 0;
            queue.entries.retain(|entry| {
                let keep = index >= first || !entry.exiting;
                index += 1;
                keep
            });
        }
    }
    cx.refresh_windows();
    ToastHandle(id)
}

/// `from` is the window it is dismissed in, when known.
fn dismiss(id: u64, reason: ToastDismissReason, from: Option<WindowId>, cx: &mut App) {
    if !cx.has_global::<ToastQueue>() {
        return;
    }
    let on_hide = cx.update_default_global(|queue: &mut ToastQueue, _| {
        let index = queue.entries.iter().position(|entry| entry.id == id)?;
        if queue.entries[index].exiting {
            return None;
        }
        let on_hide = queue.entries[index].options.on_hide.clone();
        if index < queue.first_visible() {
            // Not on screen: nothing to animate out.
            queue.entries.remove(index);
        } else {
            queue.entries[index].exiting = true;
        }
        Some(on_hide)
    });
    if let Some(on_hide) = on_hide {
        if let Some(on_hide) = on_hide {
            // GPUI lends a window to one update at a time, and this may run
            // in one of its own.
            cx.defer(move |cx| {
                if let Some(window) = window_with_toasts(from, cx) {
                    let _ = window.update(cx, |_, window, cx| on_hide(&reason, window, cx));
                }
            });
        }
        cx.refresh_windows();
    }
}

/// The window a toast leaves: `from`, or else one that draws toasts, the
/// active one first.
fn window_with_toasts(from: Option<WindowId>, cx: &App) -> Option<AnyWindowHandle> {
    let active = cx.active_window().map(|window| window.window_id());
    let draws_toasts = |id: WindowId| {
        cx.try_global::<ToastFocus>()
            .and_then(|focus| focus.windows.get(&id))
            .is_some()
    };
    cx.windows().into_iter().max_by_key(|window| {
        let id = window.window_id();
        (from == Some(id), draws_toasts(id), active == Some(id))
    })
}

fn remove(id: u64, cx: &mut App) {
    if cx.has_global::<ToastQueue>() {
        cx.update_default_global(|queue: &mut ToastQueue, _| {
            queue
                .entries
                .retain(|entry| !(entry.id == id && entry.exiting));
        });
        cx.refresh_windows();
    }
}

/// Where F6 goes in each window: the toasts its viewport drew last, as
/// Astryx's viewport listens for F6 on the whole document.
#[derive(Default)]
struct ToastFocus {
    windows: HashMap<WindowId, WindowToasts>,
    _intercept: Option<Subscription>,
}

#[derive(Default)]
struct WindowToasts {
    /// Oldest first.
    cards: Vec<ToastCard>,
    /// What had focus before it moved in, by F6, Tab or a press, where it
    /// returns once the last toast has gone.
    previous: Option<FocusHandle>,
}

struct ToastCard {
    id: u64,
    focus: FocusHandle,
    exiting: bool,
}

/// Focuses the first control in a toast, else its card.
fn focus_card(card: &FocusHandle, window: &mut Window, cx: &mut App) {
    window.focus(card, cx);
    window.focus_next(cx);
    if !card.contains_focused(window, cx) {
        window.focus(card, cx);
    }
}

impl Global for ToastFocus {}

impl ToastFocus {
    fn update(window: &mut Window, cx: &mut App, mut cards: Vec<ToastCard>) {
        let handle = window.window_handle().window_id();
        if cards.is_empty() && !cx.has_global::<ToastFocus>() {
            return;
        }
        if cx.default_global::<ToastFocus>()._intercept.is_none() {
            let intercept = cx.intercept_keystrokes(Self::on_keystroke);
            cx.global_mut::<ToastFocus>()._intercept = Some(intercept);
        }
        cards.sort_by_key(|card| card.id);
        let before = cx
            .global_mut::<ToastFocus>()
            .windows
            .remove(&handle)
            .unwrap_or_default();
        let mut previous = before.previous;
        let holder = before
            .cards
            .iter()
            .find(|card| card.focus.contains_focused(window, cx));
        match holder {
            None => {
                let outside = window.focused(cx).filter(|_| {
                    !cards
                        .iter()
                        .any(|card| card.focus.contains_focused(window, cx))
                });
                previous = outside.or(previous);
            }
            // Focus leaves with its toast: to the nearest one after it, then
            // before it, else back to where it came from.
            Some(gone) if cards.iter().all(|card| card.id != gone.id) => {
                let stays = |card: &&ToastCard| !card.exiting;
                let next = cards
                    .iter()
                    .filter(stays)
                    .find(|card| card.id > gone.id)
                    .or_else(|| cards.iter().rev().filter(stays).find(|c| c.id < gone.id))
                    .map(|card| card.focus.clone());
                let back = previous.clone();
                window.defer(cx, move |window, cx| {
                    if window.focused(cx).is_some() {
                        return;
                    }
                    if let Some(next) = next {
                        focus_card(&next, window, cx);
                    } else if let Some(back) = back {
                        window.focus(&back, cx);
                    }
                });
            }
            Some(_) => {}
        }
        if cards.is_empty() {
            return;
        }
        let toasts = WindowToasts { cards, previous };
        let windows = &mut cx.global_mut::<ToastFocus>().windows;
        windows.insert(handle, toasts);
    }

    fn on_keystroke(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) {
        let keystroke = &event.keystroke;
        if keystroke.key != "f6" || keystroke.modifiers.modified() {
            return;
        }
        let handle = window.window_handle().window_id();
        let Some(toasts) = cx.global::<ToastFocus>().windows.get(&handle) else {
            return;
        };
        let cards = &toasts.cards;
        let Some(newest) = cards.last().map(|card| card.focus.clone()) else {
            return;
        };
        if cards
            .iter()
            .any(|card| card.focus.contains_focused(window, cx))
        {
            return;
        }
        focus_card(&newest, window, cx);
        cx.stop_propagation();
    }
}

/// The distance a [`ToastViewport`] keeps from each window edge, beyond its
/// own gutter: room for a bar floating over that edge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ToastInset {
    pub top: f32,
    pub bottom: f32,
    pub start: f32,
    pub end: f32,
}

/// Where [`show_toast`]'s toasts appear, as Astryx's `ToastViewport`: a
/// stack in a corner of the window, over everything else, the newest
/// nearest the edge. Place one in the window's root view.
///
/// Each toast opens its row and fades in, and folds away when dismissed.
/// At most [`max_visible`](Self::max_visible) show; older ones wait their
/// turn. F6 moves focus to the newest toast, from where Tab reaches its
/// controls. The stack is a region named "Notifications" while it holds
/// toasts, and each toast a live region: assertive for errors, polite
/// otherwise.
///
/// ```no_run
/// # use gpui_asterism::*;
/// ToastViewport::new().position(ToastPosition::TopEnd).max_visible(3);
/// ```
#[derive(IntoElement)]
pub struct ToastViewport {
    position: ToastPosition,
    max_visible: usize,
    inset: ToastInset,
}

impl Default for ToastViewport {
    fn default() -> Self {
        Self::new()
    }
}

impl ToastViewport {
    pub fn new() -> Self {
        Self {
            position: ToastPosition::default(),
            max_visible: 5,
            inset: ToastInset::default(),
        }
    }

    #[must_use]
    pub fn position(mut self, position: ToastPosition) -> Self {
        self.position = position;
        self
    }

    /// How many toasts show at once (5 by default); 0 shows every one.
    #[must_use]
    pub fn max_visible(mut self, max_visible: usize) -> Self {
        self.max_visible = max_visible;
        self
    }

    #[must_use]
    pub fn inset(mut self, inset: ToastInset) -> Self {
        self.inset = inset;
        self
    }
}

impl RenderOnce for ToastViewport {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let queue = cx.default_global::<ToastQueue>();
        queue.max_visible = self.max_visible;
        let first = queue.first_visible();
        let shown: Vec<(u64, u64, ToastOptions, bool)> = queue.entries[first..]
            .iter()
            .map(|entry| (entry.id, entry.row, entry.options.clone(), entry.exiting))
            .collect();
        if shown.is_empty() {
            ToastFocus::update(window, cx, Vec::new());
            return div().into_any_element();
        }

        let t = cx.tokens();
        let from_top = matches!(
            self.position,
            ToastPosition::TopEnd | ToastPosition::TopStart
        );
        let (fast, ease) = (t.motion.duration.fast, t.motion.ease.standard);
        let mut cards = Vec::new();
        let mut rows = Vec::new();
        let count = shown.len();
        // Nearest the edge last: the newest at the bottom of a bottom
        // stack, at the top of a top one.
        let ordered: Vec<_> = if from_top {
            shown.into_iter().rev().collect()
        } else {
            shown
        };
        for (index, (id, row, options, exiting)) in ordered.into_iter().enumerate() {
            let row_id = ElementId::NamedInteger("astryx-toast-row".into(), row);
            let presence = Presence::new(child_id(&row_id, "presence"), !exiting)
                .transition(Transition::new(fast).ease(move |p| ease.ease(p)))
                .sample(window, cx);
            if exiting && presence.phase == PresencePhase::Absent {
                window.defer(cx, move |_, cx| remove(id, cx));
                continue;
            }
            let focus = window
                .use_keyed_state(child_id(&row_id, "focus"), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone();
            cards.push(ToastCard {
                id,
                focus: focus.clone(),
                exiting,
            });
            let height = window
                .use_keyed_state(child_id(&row_id, "height"), cx, |_, _| {
                    Rc::new(Cell::new(None::<Pixels>))
                })
                .read(cx)
                .clone();
            let end_content = options.end_content.as_ref().map(|build| build(window, cx));
            let mut card = Toast::new(
                ElementId::NamedInteger("astryx-toast".into(), row),
                options.body.clone(),
            )
            .kind(options.kind)
            .auto_hide_duration(options.auto_hide_duration)
            .exiting(exiting)
            .on_dismiss(move |reason, window, cx| {
                dismiss(id, *reason, Some(window.window_handle().window_id()), cx);
            })
            .when_some(options.auto_hide, Toast::auto_hide)
            .when_some(end_content, Toast::end_content)
            .when_some(options.render_content.clone(), |card, render| {
                card.render_content(move |content, window, cx| render(content, window, cx))
            });
            card.animated = true;
            card.from_top = from_top;
            card.timer_key = id;
            card.live = true;
            card.focus = Some(focus);

            let gap = if index + 1 == count { 0.0 } else { t.space.s2 };
            let p = presence.progress;
            let measured = height.clone();
            rows.push(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .min_w_0()
                    // The row opens from nothing and folds back, clipped
                    // while it moves.
                    .when(p < 1.0, |this| {
                        let full = height.get().unwrap_or_default() + px(gap);
                        this.h(full * p).overflow_hidden()
                    })
                    .pb(px(gap * p))
                    .on_children_prepainted(move |bounds, _, _| {
                        if let Some(bounds) = bounds.first() {
                            measured.set(Some(bounds.size.height));
                        }
                    })
                    .child(div().flex_none().w_full().occlude().child(card)),
            );
        }

        let viewport = window.viewport_size();
        let gutter = t.space.s4;
        let inset = self.inset;
        let rtl = LayoutDirection::global(cx).is_rtl();
        let (left, right) = if rtl {
            (gutter + inset.end, gutter + inset.start)
        } else {
            (gutter + inset.start, gutter + inset.end)
        };
        let width = px(WIDTH)
            .min(viewport.width - px(left + right))
            .max(px(0.0));
        let at_start = matches!(
            self.position,
            ToastPosition::TopStart | ToastPosition::BottomStart
        );
        let on_left = at_start != rtl;
        let x = if on_left {
            px(left)
        } else {
            viewport.width - px(right)
        };
        let (anchor, y) = match (from_top, on_left) {
            (true, true) => (Anchor::TopLeft, px(gutter + inset.top)),
            (true, false) => (Anchor::TopRight, px(gutter + inset.top)),
            (false, true) => (
                Anchor::BottomLeft,
                viewport.height - px(gutter + inset.bottom),
            ),
            (false, false) => (
                Anchor::BottomRight,
                viewport.height - px(gutter + inset.bottom),
            ),
        };
        let stack = div()
            .id("astryx-toast-viewport")
            .role(Role::Region)
            .aria_label(translate(cx, "@astryx.toast.viewport", &[]))
            .flex()
            .flex_col()
            .w(width)
            .children(rows);
        ToastFocus::update(window, cx, cards);
        div()
            .absolute()
            .size_0()
            .child(
                deferred(
                    anchored()
                        .anchor(anchor)
                        .position(point(x, y))
                        .child(layered(stack)),
                )
                // Astryx puts the viewport in the top layer, over open
                // dialogs too.
                .with_priority(TOP_PRIORITY),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_builder() {
        let toast = Toast::new("t", "Saved")
            .kind(ToastType::Error)
            .end_content(div())
            .auto_hide(true)
            .auto_hide_duration(Duration::from_secs(2))
            .on_dismiss(|_, _, _| {})
            .render_content(|content, _, _| content.body);
        assert_eq!(toast.kind, ToastType::Error);
        assert!(toast.end_content.is_some());
        assert_eq!(toast.auto_hide, Some(true));
        assert_eq!(toast.auto_hide_duration, Duration::from_secs(2));
        assert!(toast.on_dismiss.is_some() && toast.render_content.is_some());
    }

    #[test]
    fn options_builder() {
        let options = ToastOptions::new("Archived")
            .kind(ToastType::Error)
            .auto_hide(false)
            .auto_hide_duration(Duration::from_secs(1))
            .end_content(|_, _| div().into_any_element())
            .render_content(|content, _, _| content.body)
            .unique_id("archive")
            .collision_behavior(ToastCollisionBehavior::Ignore)
            .on_hide(|_, _, _| {});
        assert_eq!(options.body.as_ref(), "Archived");
        assert_eq!(options.kind, ToastType::Error);
        assert_eq!(options.auto_hide, Some(false));
        assert_eq!(options.unique_id.as_deref(), Some("archive"));
        assert_eq!(options.collision_behavior, ToastCollisionBehavior::Ignore);
        assert!(options.end_content.is_some() && options.render_content.is_some());
        assert!(options.on_hide.is_some());
    }

    #[test]
    fn a_dark_fill_takes_light_text() {
        let tokens = asterism_tokens::themes::ALL[0].light;
        let side = inverted_side(Color::rgba(0x1c2b33ff), &tokens);
        assert_eq!(side, MediaThemeMode::Dark);
        let pale = inverted_side(Color::rgba(0xf1f4f7ff), &tokens);
        assert_ne!(pale, MediaThemeMode::Dark);
    }

    #[test]
    fn viewport_builder() {
        let viewport = ToastViewport::new()
            .position(ToastPosition::TopStart)
            .max_visible(3)
            .inset(ToastInset {
                top: 56.0,
                ..ToastInset::default()
            });
        assert_eq!(viewport.position, ToastPosition::TopStart);
        assert_eq!(viewport.max_visible, 3);
        assert_eq!(viewport.inset.top, 56.0);
    }
}
