use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use asterism_tokens::{Component, TypeStyle};
use gpui::{
    AnyElement, App, ElementId, FocusHandle, IntoElement, ParentElement, Pixels, Point, RenderOnce,
    SharedString, Styled as _, Window,
    base::{
        AlertDialog as BaseAlertDialog, LayoutDirection, layer_priority,
        motion::{self, Transition},
    },
    point,
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{div, layered};

use super::{
    Button, ButtonVariant, Heading, LayoutHeader, SpacingStep, Text, TextColor, drop_shadows,
    focus,
    icon::{Glyph, current_color_icon},
    modal::{Backdrop, WindowEscape, track_focus},
    padding_box,
};
use crate::{
    AsterismStyled as _,
    components::{AstryxValue as _, astryx_values},
    container::{self, AlignsEdges, Container, LayoutVars},
    fade,
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// The shape of a [`Dialog`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DialogVariant {
    /// A raised surface centered over the page.
    #[default]
    Standard,
    /// The whole window, without corners or a border. Its shadow falls
    /// outside the window.
    Fullscreen,
}

/// What may dismiss a [`Dialog`], as Astryx's `purpose`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DialogPurpose {
    /// Nothing but the dialog's own actions: Escape and the backdrop do not
    /// close it. Announced as an alert dialog.
    Required,
    /// Escape, but not a click on the backdrop, which would lose input.
    Form,
    /// Escape and a click on the backdrop.
    #[default]
    Info,
}

astryx_values!(DialogVariant { Standard => "standard", Fullscreen => "fullscreen" });
astryx_values!(DialogPurpose { Required => "required", Form => "form", Info => "info" });

/// Which edges of a [`DialogHeader`]'s end content reach into the header's
/// padding by a spacing step, so a ghost button's edge lines up with the
/// padding instead of its glyph sitting a step inside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EdgeCompensation {
    /// The end edge.
    Inline,
    /// The top edge.
    Block,
    /// Both.
    All,
}

astryx_values!(EdgeCompensation { Inline => "inline", Block => "block", All => "all" });

/// Astryx's default `width`, in pixels (`Dialog.tsx`).
const DEFAULT_WIDTH: f32 = 400.0;
/// Astryx's default `maxHeight`, `75dvh`, as a fraction of the window.
const DEFAULT_MAX_HEIGHT: f32 = 0.75;

/// Where a [`Dialog`] rests, as Astryx's `DialogPosition`: offsets from the
/// window's edges, in place of centering. `start` and `end` are the inline
/// edges, mirrored in a right-to-left layout. An axis with no offset puts
/// the dialog at the window's top or start edge, as Chrome places a
/// positioned `<dialog>`; when both offsets of an axis are given, `top` and
/// `start` win, the dialog keeping its size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DialogPosition {
    pub top: Option<Pixels>,
    pub bottom: Option<Pixels>,
    pub start: Option<Pixels>,
    pub end: Option<Pixels>,
}
/// How far Astryx's dialog travels as it enters, from its opener toward the
/// window's center (`getDialogDirection`'s `distance`).
const ENTRANCE_DISTANCE: f32 = 16.0;

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// What an [`AlertDialog`](super::AlertDialog) makes of its dialog: an
/// alert dialog with a description, which focuses one of its controls
/// (Cancel) as it opens, and reads its `alert-dialog` theme rules.
pub(crate) struct AlertRole {
    pub(crate) description: SharedString,
    pub(crate) initial_focus: FocusHandle,
}

/// A modal dialog, as Astryx's `Dialog`: a raised surface over a dimmed
/// page that keeps focus inside it until it closes.
///
/// The dialog is controlled: it shows while [`open`](Self::open) says so,
/// and [`on_open_change`](Self::on_open_change) reports `false` when the user
/// asks to close it (Escape, a click on the backdrop, as its
/// [`purpose`](Self::purpose) allows, or a [`DialogHeader`]'s close button).
/// Opening moves focus into the dialog and closing gives it back to what had
/// it (`gpui-base`'s `Dialog` traps Tab inside).
///
/// ```no_run
/// # use gpui_asterism::*;
/// Dialog::new("delete")
///     .open(true)
///     .on_open_change(|open, _, _| println!("open: {open}"))
///     .header(DialogHeader::new("delete-header", "Delete file?").on_open_change(|_, _, _| {}))
///     .child(Text::new("The file moves to the trash."));
/// ```
#[derive(IntoElement)]
pub struct Dialog {
    id: ElementId,
    open: bool,
    on_open_change: Option<OpenChange>,
    header: Option<DialogHeader>,
    children: Vec<AnyElement>,
    width: Option<Pixels>,
    max_height: Option<Pixels>,
    variant: DialogVariant,
    purpose: DialogPurpose,
    padding: Option<SpacingStep>,
    position: Option<DialogPosition>,
    inline: bool,
    aria_label: Option<SharedString>,
    alert: Option<AlertRole>,
}

impl Dialog {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            open: false,
            on_open_change: None,
            header: None,
            children: Vec::new(),
            width: None,
            max_height: None,
            variant: DialogVariant::default(),
            purpose: DialogPurpose::default(),
            padding: None,
            position: None,
            inline: false,
            aria_label: None,
            alert: None,
        }
    }

    #[must_use]
    pub(crate) fn alert(mut self, alert: AlertRole) -> Self {
        self.alert = Some(alert);
        self
    }

    /// Shows the dialog while `open`.
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Called with `false` when the user asks to close the dialog, by
    /// reference so `cx.listener` fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// The header, first in the dialog; its title names the dialog for
    /// assistive technology unless [`aria_label`](Self::aria_label) does.
    #[must_use]
    pub fn header(mut self, header: DialogHeader) -> Self {
        self.header = Some(header);
        self
    }

    /// The preferred width, 400 pixels by default. The dialog keeps the
    /// spacing scale's step 4 from each window edge.
    #[must_use]
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// The most the dialog grows to, three quarters of the window by
    /// default; content past it is clipped.
    #[must_use]
    pub fn max_height(mut self, max_height: impl Into<Pixels>) -> Self {
        self.max_height = Some(max_height.into());
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: DialogVariant) -> Self {
        self.variant = variant;
        self
    }

    #[must_use]
    pub fn purpose(mut self, purpose: DialogPurpose) -> Self {
        self.purpose = purpose;
        self
    }

    /// Padding inside the surface. Defaults to the spacing
    /// scale's step 4.
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Rests the dialog at offsets from the window's edges instead of its
    /// center. A fullscreen dialog ignores it.
    #[must_use]
    pub fn position(mut self, position: DialogPosition) -> Self {
        self.position = Some(position);
        self
    }

    /// Draws the open dialog's surface where it is written, as Astryx's
    /// `isInline`: no backdrop, no entrance, and none of the modal
    /// behavior (focus, Escape, the backdrop's dismissal). For previews of
    /// a dialog in documentation or a gallery.
    #[must_use]
    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }

    /// The name assistive technology reads, over the title of the
    /// [`header`](Self::header). Give one when the header sits in a
    /// [`Layout`](crate::Layout), where the dialog does not see its title.
    #[must_use]
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }
}

impl ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// What a dialog remembers between frames.
#[derive(Default)]
struct DialogState {
    was_open: Cell<bool>,
    /// What had focus when the dialog opened, focused again as it closes.
    opener: RefCell<Option<FocusHandle>>,
    /// Where the dialog enters from, relative to where it settles.
    from: Cell<Point<Pixels>>,
    escape: WindowEscape,
}

/// Astryx's `getDialogDirection`: the way from the opener's center toward
/// the window's center, `ENTRANCE_DISTANCE` long, in whole pixels. The
/// opener is the focused control, else the pointer that opened the dialog;
/// with neither the dialog rises from below.
fn entrance_offset(opener: Option<&FocusHandle>, window: &Window) -> Point<Pixels> {
    let origin = opener
        .and_then(focus::bounds_of)
        .map(|bounds| bounds.center())
        .or_else(|| (!window.last_input_was_keyboard()).then(|| window.mouse_position()));
    let Some(origin) = origin else {
        return point(px(0.0), px(ENTRANCE_DISTANCE));
    };
    let viewport = window.viewport_size();
    let dx = f32::from(origin.x - viewport.width / 2.0);
    let dy = f32::from(origin.y - viewport.height / 2.0);
    let distance = dx.hypot(dy);
    let distance = if distance == 0.0 { 1.0 } else { distance };
    point(
        px((dx / distance * ENTRANCE_DISTANCE).round()),
        px((dy / distance * ENTRANCE_DISTANCE).round()),
    )
}

/// Astryx's dialog entrance, keyed by `id`: the dialog fades in and moves
/// into place from its opener's side over `--duration-medium-max` on
/// `--ease-standard`. It also grows from 95%, which GPUI cannot do: it
/// cannot scale an element. Under reduced motion it appears at once.
/// Returns the progress, 0 to 1.
fn entrance(id: &ElementId, open: bool, window: &mut Window, cx: &mut App) -> f32 {
    let id = ElementId::NamedChild(std::sync::Arc::new(id.clone()), "entrance".into());
    let t = cx.tokens();
    let (duration, ease) = (t.motion.duration.medium_max, t.motion.ease.standard);
    let policy = if open {
        Transition::new(duration).ease(move |p| ease.ease(p))
    } else {
        // Closing is at once, and the next opening enters again.
        Transition::new(Duration::ZERO)
    };
    motion::transition(id, f32::from(u8::from(open)), policy, window, cx)
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open = self.open;
        // `gpui-base`'s dialog makes a focus handle per build; the trap and
        // its key context need the same one every frame.
        let focus = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let state = window
            .use_keyed_state((self.id.clone(), "state"), cx, |_, _| {
                Rc::new(DialogState::default())
            })
            .read(cx)
            .clone();
        let inline = self.inline;
        // An inline dialog is no modal: it takes no focus and gives none back.
        let modal = open && !inline;
        let was_open = state.was_open.replace(modal);
        if modal && !was_open {
            let opener = window.focused(cx);
            state.from.set(entrance_offset(opener.as_ref(), window));
            *state.opener.borrow_mut() = opener;
            let focus = self
                .alert
                .as_ref()
                .map_or(&focus, |alert| &alert.initial_focus)
                .clone();
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }
        let opener = state.opener.borrow().clone().filter(|_| modal);
        let inside = track_focus(&self.id, &focus, opener, window, cx);
        if !modal && was_open {
            let opener = state.opener.borrow_mut().take();
            if let Some(opener) = opener.filter(|_| inside) {
                window.defer(cx, move |window, cx| window.focus(&opener, cx));
            }
        }
        let allow_escape = self.purpose != DialogPurpose::Required;
        state
            .escape
            .update(self.on_open_change.clone(), allow_escape);
        if modal {
            state.escape.take(&focus, window, cx);
        } else {
            state.escape.release();
        }
        let progress = if inline {
            1.0
        } else {
            entrance(&self.id, open, window, cx)
        };
        if !open {
            return div().into_any_element();
        }

        let base = cx.tokens();
        let fullscreen = self.variant == DialogVariant::Fullscreen;
        // Themes recolor text inside the dialog, its own included.
        let scoped = scoped_tokens(
            &base,
            Component::Dialog,
            &[("variant", self.variant.astryx_name())],
            cx,
        );
        let scoped = match &self.alert {
            Some(_) => scoped_tokens(
                scoped.as_ref().unwrap_or(&base),
                Component::AlertDialog,
                &[],
                cx,
            )
            .or(scoped),
            None => scoped,
        };
        let t = scoped.clone().unwrap_or(base);
        let theme = cx.theme();
        let viewport = window.viewport_size();
        let radius = if fullscreen { 0.0 } else { t.radius.container };
        let (width, max_height) = if fullscreen {
            (viewport.width, viewport.height)
        } else {
            let room = viewport.width - px(2.0 * t.space.s4);
            (
                self.width.unwrap_or(px(DEFAULT_WIDTH)).min(room),
                self.max_height
                    .unwrap_or(viewport.height * DEFAULT_MAX_HEIGHT),
            )
        };
        let padding = self.padding.unwrap_or(SpacingStep::S4).px(&t);
        // A Layout inside insets its regions by the padding, and fills at
        // most the dialog's height (Astryx's `container({maxHeight})`). The
        // dialog is an overlay: nothing outside it reaches in.
        let layout = LayoutVars {
            outer: Some([padding; 2]),
            inner: Some([padding; 2]),
            max_height: (!fullscreen).then_some(max_height),
            kind: Some("dialog"),
            ..LayoutVars::default()
        };
        let surface_color = t.color.background_surface;
        let label = self
            .aria_label
            .or_else(|| self.header.as_ref().map(|header| header.title.clone()));

        let children: Vec<AnyElement> = self
            .header
            .map(IntoElement::into_any_element)
            .into_iter()
            .chain(self.children)
            .collect();
        let last = children.len().saturating_sub(1);
        let children = children.into_iter().enumerate().map(|(i, child)| {
            let (first, last) = (i == 0, i == last);
            let corners = [
                if first { radius } else { 0.0 },
                if first { radius } else { 0.0 },
                if last { radius } else { 0.0 },
                if last { radius } else { 0.0 },
            ];
            let child = fade::publish_backdrop(surface_color, child, cx);
            let child = container::publish_scoped(AlignsEdges(false), child);
            container::publish(
                Container {
                    padding: [padding; 4],
                    corners,
                    border_width: 0.0,
                    first,
                    last,
                    layout,
                },
                child,
            )
        });
        let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.high)
            .into_iter()
            .partition(|shadow| shadow.inset);
        // The fullscreen dialog only fades in.
        let from = if fullscreen || inline {
            point(px(0.0), px(0.0))
        } else {
            state.from.get()
        };
        let shift = point(from.x * (1.0 - progress), from.y * (1.0 - progress));
        let position = self.position.filter(|_| !fullscreen && !inline);
        let rtl = LayoutDirection::global(cx).is_rtl();

        let surface = gpui::base::DialogPopup::new()
            .map(|this| match position {
                None => this.relative().left(shift.x).top(shift.y),
                Some(position) => {
                    let this = match (position.top, position.bottom) {
                        (Some(top), _) => this.top(top + shift.y),
                        (None, Some(bottom)) => this.bottom(bottom - shift.y),
                        (None, None) => this.top(shift.y),
                    };
                    let (from_left, from_right) = if rtl {
                        (position.end, position.start)
                    } else {
                        (position.start, position.end)
                    };
                    // The start offset wins, as CSS resolves an over-constrained
                    // box of a set width; with neither, the start edge.
                    let this = match (from_left, from_right, rtl) {
                        (Some(left), _, false) | (Some(left), None, true) => {
                            this.left(left + shift.x)
                        }
                        (_, Some(right), _) => this.right(right - shift.x),
                        (None, None, false) => this.left(shift.x),
                        (None, None, true) => this.right(-shift.x),
                    };
                    this.absolute()
                }
            })
            .when(inline, |this| this.max_w_full())
            .when(progress < 1.0, |this| this.opacity(progress))
            .flex()
            .flex_col()
            .w(width)
            .max_h(max_height)
            .when(fullscreen, |this| this.h(viewport.height))
            .rounded(px(radius))
            .bg(surface_color.hsla())
            .text_color(t.color.text_primary.hsla())
            .font_stack(theme.body_font())
            .type_style(&t.text.body)
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, [radius; 4], 0.0))
            })
            // Before the content, so the shadow paints under it.
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(0.0, [radius; 4]).shadow(inset))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .rounded(px(radius))
                    .p(px(padding))
                    .children(children),
            );
        let surface = scope(scoped, surface);
        if inline {
            return surface.into_any_element();
        }

        let handler = self.on_open_change;
        let report = move |open: bool, window: &mut Window, cx: &mut App| {
            if let Some(handler) = &handler {
                handler(&open, window, cx);
            }
        };
        let backdrop = div().size_full().bg(t.color.overlay.hsla());
        let backdrop = if self.purpose == DialogPurpose::Info {
            let dismiss = report.clone();
            Backdrop::new(backdrop, move |window, cx| dismiss(false, window, cx)).into_any_element()
        } else {
            backdrop.into_any_element()
        };
        // Escape stays bound for a required dialog, which takes the press
        // without closing, as Astryx's blocking layer does. Enter never
        // closes an Astryx dialog: it goes on to the focused control, as a
        // button's Enter would in a browser.
        macro_rules! modal {
            ($host:expr) => {
                $host
                    .layer(dialog_layer(), true)
                    .focus_handle(focus)
                    .open(true)
                    .on_ok(|_, _, cx| {
                        cx.propagate();
                        false
                    })
                    .on_cancel(move |_, _, _| allow_escape)
                    .on_open_change(move |open, _, window, cx| report(open, window, cx))
                    .backdrop(backdrop)
                    .popup(layered(surface))
                    .into_any_element()
            };
        }
        match (self.purpose, self.alert) {
            (_, Some(alert)) => modal!(
                BaseAlertDialog::new(cx)
                    .when_some(label, BaseAlertDialog::accessibility_label)
                    .accessibility_description(alert.description)
            ),
            // Its alert role is Astryx's for a required dialog, which takes
            // no description.
            (DialogPurpose::Required, None) => modal!(
                BaseAlertDialog::new(cx).when_some(label, BaseAlertDialog::accessibility_label)
            ),
            (_, None) => modal!(
                gpui::base::Dialog::new(cx)
                    .close_on_backdrop_press(false)
                    .when_some(label, gpui::base::Dialog::accessibility_label)
            ),
        }
    }
}

/// How many dialogs the one being rendered is inside, which stacks it above
/// them and their popovers: GPUI Kit gives each level a stride of priorities.
pub(super) fn dialog_layer() -> usize {
    const LAYER_STRIDE: usize = 1000;
    layer_priority(0) / LAYER_STRIDE
}

/// The header of a [`Dialog`], as Astryx's `DialogHeader`: a level 2
/// heading with an optional subtitle, content before and after it, and a
/// close button when it has [`on_open_change`](Self::on_open_change).
#[derive(IntoElement)]
pub struct DialogHeader {
    id: ElementId,
    title: SharedString,
    subtitle: Option<SharedString>,
    on_open_change: Option<OpenChange>,
    start_content: Option<AnyElement>,
    end_content: Option<AnyElement>,
    end_content_edge_compensation: Option<EdgeCompensation>,
    pub(super) has_divider: Option<bool>,
}

impl DialogHeader {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            on_open_change: None,
            start_content: None,
            end_content: None,
            end_content_edge_compensation: None,
            has_divider: None,
        }
    }

    /// Smaller, secondary text below the title.
    #[must_use]
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into()).filter(|s| !s.is_empty());
        self
    }

    /// Shows a close button, which calls `handler` with `false`.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Content before the title, such as a back button.
    #[must_use]
    pub fn start_content(mut self, content: impl IntoElement) -> Self {
        self.start_content = Some(content.into_any_element());
        self
    }

    /// Content after the title, before the close button.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    /// Which edges of the end slot reach into the padding. Defaults to
    /// both with a close button, else neither.
    #[must_use]
    pub fn end_content_edge_compensation(mut self, edges: EdgeCompensation) -> Self {
        self.end_content_edge_compensation = Some(edges);
        self
    }

    /// A border along the header's bottom edge. Without one, in a
    /// [`Layout`](crate::Layout), the header shares one gap with the
    /// content. Defaults to the Layout's
    /// [`default_has_dividers`](crate::Layout::default_has_dividers), else
    /// none.
    #[must_use]
    pub fn has_divider(mut self, has_divider: bool) -> Self {
        self.has_divider = Some(has_divider);
        self
    }
}

impl RenderOnce for DialogHeader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let theme = cx.theme();
        let icon_size = f32::from(window.rem_size());
        let close = self.on_open_change.map(|handler| {
            let label = translate(cx, "@astryx.dialog.close", &[]);
            Button::new(
                ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "close".into()),
                label.clone(),
            )
            .variant(ButtonVariant::Ghost)
            .icon_only(true)
            // Astryx's `sm` icon in a medium button (`iconSizeByButtonSize`).
            .icon(current_color_icon(
                Glyph::Close.of(theme.astryx().icons),
                icon_size,
                0.0,
            ))
            .tooltip(label)
            .on_click(move |_, window, cx| handler(&false, window, cx))
        });
        let has_close = close.is_some();
        let has_end = has_close || self.end_content.is_some();
        // The title centered on the medium close button, which bleeds into
        // the padding by a spacing step. The row takes the most negative
        // offset; each slot its own less the row's (`DialogHeader.tsx`).
        let heading = t.text.heading_2;
        let title_offset =
            t.size.element_md / 2.0 - t.space.s2 - heading.size * heading.leading / 2.0;
        let (block, inline) = match self.end_content_edge_compensation {
            None => (has_close, has_close),
            Some(EdgeCompensation::Inline) => (false, true),
            Some(EdgeCompensation::Block) => (true, false),
            Some(EdgeCompensation::All) => (true, true),
        };
        let end_offset = if block && has_end { -t.space.s2 } else { 0.0 };
        let row = title_offset.min(end_offset).min(0.0);
        let subtitle_style = TypeStyle {
            size: t.font.size.sm,
            ..t.text.body
        };
        // Astryx's `LayoutHeader` insets the row by the container's padding.
        LayoutHeader::new()
            .when_some(self.has_divider, LayoutHeader::has_divider)
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(t.space.s3))
                    .my(px(row))
                    .when_some(self.start_content, |this, content| {
                        this.child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .gap(px(t.space.s2))
                                .my(px(-row))
                                .child(content),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(t.space.s0))
                            .flex_1()
                            .min_w_0()
                            .my(px(title_offset - row))
                            .child(Heading::new(2, self.title))
                            .when_some(self.subtitle, |this, subtitle| {
                                this.child(
                                    Text::new(subtitle)
                                        .color(TextColor::Secondary)
                                        .font_stack(theme.body_font())
                                        .type_style(&subtitle_style),
                                )
                            }),
                    )
                    .when(has_end, |this| {
                        this.child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .gap(px(t.space.s2))
                                .my(px(end_offset - row))
                                .when(inline, |this| this.mr(px(-t.space.s2)))
                                .children(self.end_content)
                                .children(close),
                        )
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_builder() {
        let dialog = Dialog::new("d")
            .open(true)
            .on_open_change(|_, _, _| {})
            .header(DialogHeader::new("h", "Title"))
            .width(px(560.0))
            .max_height(px(300.0))
            .variant(DialogVariant::Fullscreen)
            .purpose(DialogPurpose::Form)
            .padding(SpacingStep::S2)
            .position(DialogPosition {
                top: Some(px(40.0)),
                ..DialogPosition::default()
            })
            .inline(true)
            .aria_label("Named")
            .child("Body");
        assert!(dialog.open && dialog.on_open_change.is_some());
        assert!(dialog.inline);
        assert_eq!(dialog.position.and_then(|p| p.top), Some(px(40.0)));
        assert_eq!(
            dialog.header.as_ref().map(|h| h.title.as_ref()),
            Some("Title")
        );
        assert_eq!(dialog.width, Some(px(560.0)));
        assert_eq!(dialog.max_height, Some(px(300.0)));
        assert_eq!(dialog.variant, DialogVariant::Fullscreen);
        assert_eq!(dialog.purpose, DialogPurpose::Form);
        assert_eq!(dialog.padding, Some(SpacingStep::S2));
        assert_eq!(dialog.aria_label.as_deref(), Some("Named"));
        assert_eq!(dialog.children.len(), 1);
    }

    #[test]
    fn dialog_header_builder() {
        let header = DialogHeader::new("h", "Title")
            .subtitle("Sub")
            .on_open_change(|_, _, _| {})
            .start_content("Back")
            .end_content("Act")
            .end_content_edge_compensation(EdgeCompensation::Block)
            .has_divider(true);
        assert_eq!(header.subtitle.as_deref(), Some("Sub"));
        assert!(header.on_open_change.is_some());
        assert!(header.start_content.is_some() && header.end_content.is_some());
        assert_eq!(
            header.end_content_edge_compensation,
            Some(EdgeCompensation::Block)
        );
        assert_eq!(header.has_divider, Some(true));
        assert_eq!(DialogHeader::new("h", "T").subtitle("").subtitle, None);
    }
}
