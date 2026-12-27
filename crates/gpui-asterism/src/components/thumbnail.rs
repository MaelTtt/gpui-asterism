//! Astryx's `Thumbnail`: a square preview of an image attachment.

use std::{cell::Cell, rc::Rc, sync::Arc};

use asterism_tokens::{Component, Icon, IconPaint};
use gpui::{
    AnyElement, App, ClickEvent, CursorStyle, ElementId, Hsla, ImageSource, ImgResourceLoader,
    InteractiveElement as _, IntoElement, MouseButton, ObjectFit, ParentElement as _,
    Refineable as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, StyledImage as _, Window,
    base::motion::{self, Transition},
    img,
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{self, div};

use super::{
    Button, ButtonVariant, ElementSize, Skeleton, SkeletonRadius, Spinner, SpinnerShade,
    SpinnerSize, Tooltip, astryx_values,
    focus::{ControlFocus, hover_group, outline},
    icon::{Glyph, current_color_icon, icon},
    pointer_through::pointer_through,
};
use crate::{
    aria::Aria,
    i18n::{MessageArg, translate},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// A thumbnail's click or remove handler.
type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// When a [`Thumbnail`]'s remove button shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThumbnailShowRemoveOn {
    /// While the pointer is over the thumbnail or focus is inside it.
    #[default]
    Hover,
    /// Always.
    Always,
}

astryx_values!(ThumbnailShowRemoveOn { Hover => "hover", Always => "always" });

/// Astryx's thumbnail width (`styles.root` in `Thumbnail.tsx`).
const WIDTH: f32 = 64.0;
/// The remove button's side (`removeButtonOverrides` in `Thumbnail.tsx`).
const REMOVE_SIDE: f32 = 20.0;
/// The placeholder icon's side (`ImagePlaceholder` in `Thumbnail.tsx`).
const PLACEHOLDER_SIDE: f32 = 24.0;
/// Astryx's disabled opacity.
const DISABLED_OPACITY: f32 = 0.5;

/// The image silhouette Astryx draws when there is no image to show
/// (`ImagePlaceholder` in `Thumbnail.tsx`), a redrawing of Material Icons'
/// `image` (Apache-2.0, see NOTICE).
static PLACEHOLDER: Icon = Icon {
    view_box: 24.0,
    paint: IconPaint::Fill { even_odd: false },
    paths: &[
        "M21 19V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2M8.5 13.5l2.5 3 3.5-4.5 4.5 6H5l3.5-5.5z",
    ],
};

/// A square preview of an image attachment, as Astryx's `Thumbnail`: the
/// image, cropped to fill; a pulsing skeleton while it loads with no
/// source; a placeholder icon with no source or when the image fails to
/// load. While loading with a source, a spinner on a scrim covers it.
///
/// With [`on_click`](Self::on_click) the image becomes a button that tints
/// on hover and press, to open a larger view. With
/// [`on_remove`](Self::on_remove) a small remove button sits in the top end
/// corner on a scrim that reads over any image, shown on hover and focus
/// by default. A [`label`](Self::label), such as the file name, names the
/// thumbnail and its buttons, and shows in a tooltip on hover.
///
/// ```no_run
/// # use gpui_asterism::Thumbnail;
/// Thumbnail::new("photo")
///     .src("https://example.com/beach.jpg")
///     .alt("Beach at dusk")
///     .label("beach.jpg")
///     .on_remove(|_, _, _| {});
/// ```
#[derive(IntoElement)]
pub struct Thumbnail {
    id: ElementId,
    src: Option<ImageSource>,
    alt: Option<SharedString>,
    label: Option<SharedString>,
    on_remove: Option<ClickHandler>,
    on_click: Option<ClickHandler>,
    loading: bool,
    disabled: bool,
    show_remove_on: ThumbnailShowRemoveOn,
    style: StyleRefinement,
}

impl Thumbnail {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            src: None,
            alt: None,
            label: None,
            on_remove: None,
            on_click: None,
            loading: false,
            disabled: false,
            show_remove_on: ThumbnailShowRemoveOn::default(),
            style: StyleRefinement::default(),
        }
    }

    /// The image to preview: a URL, an asset path, or an image in memory.
    #[must_use]
    pub fn src(mut self, src: impl Into<ImageSource>) -> Self {
        self.src = Some(src.into());
        self
    }

    /// What the image shows, for assistive technology. Without it the image
    /// is decorative.
    #[must_use]
    pub fn alt(mut self, alt: impl Into<SharedString>) -> Self {
        self.alt = Some(alt.into());
        self
    }

    /// The thumbnail's name, such as the file name: not drawn, but shown in
    /// a tooltip on hover and naming the thumbnail and its buttons.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Adds the remove button, which runs this.
    #[must_use]
    pub fn on_remove(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_remove = Some(Rc::new(handler));
        self
    }

    /// Makes the image a button, to open a larger view.
    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Uploading or processing: a skeleton without a source, a spinner over
    /// the image with one. The image does not open while it loads.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Dims the thumbnail and ignores the pointer; its buttons keep their
    /// tab stops but do nothing.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// When the remove button shows (on hover and focus, by default).
    #[must_use]
    pub fn show_remove_on(mut self, show_remove_on: ThumbnailShowRemoveOn) -> Self {
        self.show_remove_on = show_remove_on;
        self
    }

    /// The thumbnail's name for assistive technology: the label and the alt
    /// text, either one, or a translated "Thumbnail".
    fn accessible_name(&self, cx: &App) -> SharedString {
        match (&self.label, &self.alt) {
            (Some(label), Some(alt)) => translate(
                cx,
                "@astryx.thumbnail.nameWithAlt",
                &[
                    ("label", MessageArg::from(label.to_string())),
                    ("alt", MessageArg::from(alt.to_string())),
                ],
            ),
            (Some(name), None) | (None, Some(name)) => name.clone(),
            (None, None) => translate(cx, "@astryx.thumbnail.fallbackName", &[]),
        }
    }
}

/// The image silhouette, centered in the image's square.
fn placeholder(color: Hsla) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(icon(&PLACEHOLDER, PLACEHOLDER_SIDE, color))
        .into_any_element()
}

impl Styled for Thumbnail {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Thumbnail {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let child_id =
            |name: &'static str| ElementId::NamedChild(Arc::new(id.clone()), name.into());
        let name = self.accessible_name(cx);
        let t = cx.tokens();
        let c = &t.color;
        let radius = t.radius.element;

        // Whether a URL or asset failed to load: GPUI's image cache holds
        // the outcome, and notifies the window when a load ends.
        let failed = match &self.src {
            Some(ImageSource::Resource(resource)) => matches!(
                window.use_asset::<ImgResourceLoader>(resource, cx),
                Some(Err(_))
            ),
            _ => false,
        };
        let has_src = self.src.is_some();
        let show_skeleton = self.loading && !has_src;
        let show_image = has_src && !failed;
        let show_upload = self.loading && has_src;
        let show_placeholder = (!self.loading && !has_src) || failed;
        let interactive = self.on_click.is_some() && !self.disabled && !self.loading;
        let enabled = !self.disabled;
        // Astryx fades the whole thumbnail. GPUI fades each element on its
        // own, so the parts fade one by one and the remove button paints the
        // faded group itself (its inert look).
        let fade = if enabled { 1.0 } else { DISABLED_OPACITY };

        let open_focus = ControlFocus::new(&child_id("open"), false, window, cx);
        let remove_focus = ControlFocus::new(&child_id("remove-focus"), false, window, cx);
        let hovered = window.use_keyed_state(child_id("hovered"), cx, |_, _| false);
        // Whether the press a click ends began on the remove button, which
        // lies over the image's button: that click is the remove button's.
        let remove_pressed = window
            .use_keyed_state(child_id("remove-pressed"), cx, |_, _| {
                Rc::new(Cell::new(false))
            })
            .read(cx)
            .clone();
        let focus_within =
            open_focus.handle.is_focused(window) || remove_focus.handle.is_focused(window);
        let reveals =
            self.on_remove.is_some() && self.show_remove_on == ThumbnailShowRemoveOn::Hover;
        let shown = !reveals || focus_within || (enabled && *hovered.read(cx));
        let reveal = {
            let motion = &t.motion;
            let (duration, ease) = (motion.duration.fast, motion.ease.standard);
            motion::transition(
                child_id("reveal"),
                if shown { 1.0_f32 } else { 0.0 },
                Transition::new(duration).ease(move |p| ease.ease(p)),
                window,
                cx,
            )
        };

        let placeholder_color = c.icon_secondary.hsla();
        let image = div()
            .size_full()
            .when(!enabled, |this| this.opacity(fade))
            .when_some(self.src.clone().filter(|_| show_image), |this, src| {
                this.child(
                    img(src)
                        .size_full()
                        // GPUI clips to the square's rectangle, not its corners.
                        .rounded(px(radius))
                        .object_fit(ObjectFit::Cover)
                        // An image in memory that does not decode.
                        .with_fallback(move || placeholder(placeholder_color)),
                )
            })
            .when(show_skeleton, |this| {
                this.child(Skeleton::new(child_id("skeleton")).radius(SkeletonRadius::Radius2))
            })
            .when(show_placeholder, |this| {
                this.child(placeholder(placeholder_color))
            });
        let content: AnyElement = if self.on_click.is_some() {
            let on_click = self.on_click.clone().filter(|_| interactive);
            let remove_pressed = remove_pressed.clone();
            mirror::Button::new(child_id("open"))
                .track_focus(&open_focus.handle)
                .size_full()
                .rounded(px(radius))
                .overflow_hidden()
                .accessibility_label(translate(
                    cx,
                    "@astryx.thumbnail.open",
                    &[("accessibleName", MessageArg::from(name.to_string()))],
                ))
                .when(!interactive, Aria::aria_disabled)
                .when_some(on_click, |this, on_click| {
                    this.on_click(move |event, window, cx| {
                        if event.is_keyboard() || !remove_pressed.get() {
                            on_click(event, window, cx);
                        }
                    })
                })
                // While it loads, a press does nothing, for a clickable
                // parent either.
                .when(enabled && !interactive, |this| {
                    this.on_click(|_, _, cx| cx.stop_propagation())
                })
                .child(image)
                .into_any_element()
        } else {
            image.into_any_element()
        };

        let remove = self.on_remove.clone().map(|on_remove| {
            let label = translate(
                cx,
                "@astryx.thumbnail.remove",
                &[("accessibleName", MessageArg::from(name.to_string()))],
            );
            let close = Glyph::Close.of(cx.theme().astryx().icons);
            // Astryx Icon's `xsm` size.
            let close_side = 0.75 * f32::from(window.rem_size());
            let pressed = remove_pressed.clone();
            div()
                .absolute()
                .top(px(t.space.s1))
                .right(px(t.space.s1))
                .when(reveal < 1.0, |this| this.opacity(reveal))
                .on_mouse_down(MouseButton::Left, move |_, _, _| pressed.set(true))
                .child(
                    Button::new(child_id("remove"), label)
                        .variant(ButtonVariant::Secondary)
                        .size(ElementSize::Sm)
                        .icon_only(true)
                        .icon(current_color_icon(close, close_side, 0.0))
                        // A scrim and a light icon that read over any image.
                        .fill(c.overlay)
                        .text_primary(c.on_dark)
                        .radius((radius - t.space.s1).max(0.0))
                        .focus_handle(remove_focus.handle.clone())
                        .inert(!enabled)
                        .on_click(move |event, window, cx| {
                            cx.stop_propagation();
                            on_remove(event, window, cx);
                        })
                        .w(px(REMOVE_SIDE))
                        .h(px(REMOVE_SIDE)),
                )
        });

        let group = hover_group("thumbnail", &self.id);
        let (hover, pressed) = (c.overlay_hover.hsla(), c.overlay_pressed.hsla());
        let container = div()
            .id(child_id("image"))
            .group(group.clone())
            .relative()
            .w_full()
            .aspect_square()
            .rounded(px(radius))
            .overflow_hidden()
            .bg(c.neutral.with_alpha_factor(fade).hsla())
            .capture_any_mouse_down(move |_, _, _| remove_pressed.set(false))
            .when(enabled, |this| {
                this.on_hover(move |&over, _, cx| {
                    hovered.update(cx, |state, cx| {
                        if *state != over {
                            *state = over;
                            cx.notify();
                        }
                    });
                })
            })
            .when(interactive, |this| this.cursor(CursorStyle::PointingHand))
            .child(content)
            .when(show_image, |this| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(px(radius))
                        .when(!enabled, |this| this.opacity(fade))
                        .border(px(t.size.border_width))
                        .border_color(c.border.hsla()),
                )
            })
            // Over the image, under the scrims (Astryx's `::after`).
            .when(interactive, |this| {
                this.child(
                    div()
                        .id(child_id("tint"))
                        .absolute()
                        .inset_0()
                        .rounded(px(radius))
                        .group_hover(group.clone(), move |s| s.bg(hover))
                        .group_active(group, move |s| s.bg(pressed)),
                )
            })
            .when(show_upload, |this| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(radius))
                        .when(!enabled, |this| this.opacity(fade))
                        .bg(c.overlay.hsla())
                        .child(
                            Spinner::new(child_id("spinner"))
                                .size(SpinnerSize::Sm)
                                .shade(SpinnerShade::OnMedia)
                                .announced(),
                        ),
                )
            })
            .children(remove);

        // Focus on either button rings the image (Astryx's `focusWithin`).
        let ring = (open_focus.visible || remove_focus.visible).then(|| {
            outline(
                &t,
                t.focus.outline_color.with_alpha_factor(fade),
                [radius; 4],
                [0.0; 4],
                t.focus.outline_offset,
            )
        });
        let root = div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(WIDTH))
            .role(Role::Group)
            .aria_label(name)
            .child(container)
            .children(ring)
            .map(|mut this| {
                this.style().refine(&self.style);
                this
            });
        let tokens = scoped_tokens(&t, Component::Thumbnail, &[], cx);
        let root = pointer_through(!enabled, scope(tokens, root));
        match self.label {
            Some(label) => Tooltip::new(child_id("tooltip"), root)
                .content(label)
                .enabled(enabled)
                .into_any_element(),
            None => root.into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnail_builder() {
        let thumbnail = Thumbnail::new("t")
            .src("beach.png")
            .alt("Beach")
            .label("beach.png")
            .on_remove(|_, _, _| {})
            .on_click(|_, _, _| {})
            .loading(true)
            .disabled(true)
            .show_remove_on(ThumbnailShowRemoveOn::Always);
        assert!(thumbnail.src.is_some());
        assert_eq!(thumbnail.alt.as_deref(), Some("Beach"));
        assert_eq!(thumbnail.label.as_deref(), Some("beach.png"));
        assert!(thumbnail.on_remove.is_some());
        assert!(thumbnail.on_click.is_some());
        assert!(thumbnail.loading);
        assert!(thumbnail.disabled);
        assert_eq!(thumbnail.show_remove_on, ThumbnailShowRemoveOn::Always);
    }
}
