//! Astryx's `Overlay`: content shown over media on a scrim.

use std::{cell::Cell, rc::Rc};

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, RenderOnce, StatefulInteractiveElement as _, Styled as _, Window,
    base::motion::{self, Transition},
    canvas, hsla,
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::div;

use super::{AstryxValue as _, MediaTheme, MediaThemeMode, astryx_values};
use crate::{
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// When an [`Overlay`]'s scrim shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OverlayShowOn {
    /// Always.
    #[default]
    Always,
    /// While the pointer is over the overlay or focus is inside it.
    Hover,
    /// While focus is inside the overlay.
    Focus,
    /// The same as [`Hover`](Self::Hover).
    HoverOrFocus,
}

astryx_values!(OverlayShowOn {
    Hover => "hover",
    Always => "always",
    Focus => "focus",
    HoverOrFocus => "hover-or-focus",
});

/// An [`Overlay`]'s scrim background, which also sets the surface its
/// content is drawn for (see [`MediaTheme`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OverlayScrim {
    /// The theme's `--color-overlay`, with content drawn for a dark surface.
    #[default]
    Dark,
    /// White at 60%, with content drawn for a light surface.
    Light,
    /// No background; the content keeps the ambient theme (Astryx's
    /// `scrim={false}`).
    None,
}

astryx_values!(OverlayScrim { Dark => "dark", Light => "light", None => "false" });

/// Where an [`Overlay`]'s scrim sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OverlayPosition {
    /// Over the whole media.
    #[default]
    Fill,
    /// A strip along the bottom edge, sliding up into view.
    Bottom,
    /// A strip along the top edge, sliding down into view.
    Top,
}

astryx_values!(OverlayPosition { Fill => "fill", Bottom => "bottom", Top => "top" });

/// How an [`Overlay`] places its content on the scrim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OverlayAlign {
    /// At the top start corner.
    Start,
    /// Centered.
    Center,
    /// At the top end corner.
    #[default]
    End,
}

astryx_values!(OverlayAlign { Start => "start", Center => "center", End => "end" });

/// Astryx's light scrim, `color-mix(in srgb, white 60%, transparent)`,
/// which it has no token for yet (`OverlayScrim.tsx`).
fn light_scrim() -> Hsla {
    hsla(0.0, 0.0, 1.0, 0.6)
}

/// Content over media on a scrim, as Astryx's `Overlay`: the children are
/// the media, and the content shows on top of them, always, on hover or on
/// focus, over the whole media or as a strip along an edge. On a dark or
/// light scrim the content is drawn for that surface ([`MediaTheme`]).
///
/// Astryx copies the media's corner radius onto the overlay so the scrim
/// clips to it; GPUI cannot read a child's radius, so set it with
/// [`radius`](Self::radius). Astryx's tap to toggle on touch screens has no
/// equivalent here.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Overlay::new("hero", Button::new("view", "Quick view").variant(ButtonVariant::Ghost))
///     .show_on(OverlayShowOn::Hover)
///     .child(div().w(px(240.0)).h(px(160.0)));
/// ```
#[derive(IntoElement)]
pub struct Overlay {
    id: ElementId,
    content: AnyElement,
    children: Vec<AnyElement>,
    show_on: OverlayShowOn,
    open: Option<bool>,
    scrim: OverlayScrim,
    position: OverlayPosition,
    align: OverlayAlign,
    radius: Option<Pixels>,
}

impl Overlay {
    pub fn new(id: impl Into<ElementId>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            content: content.into_any_element(),
            children: Vec::new(),
            show_on: OverlayShowOn::default(),
            open: None,
            scrim: OverlayScrim::default(),
            position: OverlayPosition::default(),
            align: OverlayAlign::default(),
            radius: None,
        }
    }

    /// When the scrim shows (always, by default).
    #[must_use]
    pub fn show_on(mut self, show_on: OverlayShowOn) -> Self {
        self.show_on = show_on;
        self
    }

    /// Shows or hides the scrim, overriding [`show_on`](Self::show_on).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// The scrim's background (dark, by default).
    #[must_use]
    pub fn scrim(mut self, scrim: OverlayScrim) -> Self {
        self.scrim = scrim;
        self
    }

    /// Where the scrim sits (over the whole media, by default).
    #[must_use]
    pub fn position(mut self, position: OverlayPosition) -> Self {
        self.position = position;
        self
    }

    /// How the content sits on the scrim (top end corner, by default).
    #[must_use]
    pub fn align(mut self, align: OverlayAlign) -> Self {
        self.align = align;
        self
    }

    /// The media's corner radius, which the overlay clips the scrim to.
    #[must_use]
    pub fn radius(mut self, radius: impl Into<Pixels>) -> Self {
        self.radius = Some(radius.into());
        self
    }

    /// Adds media under the scrim.
    #[must_use]
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }

    /// Adds media under the scrim.
    #[must_use]
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.children
            .extend(children.into_iter().map(IntoElement::into_any_element));
        self
    }
}

impl RenderOnce for Overlay {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let child_id = |name: &str| ElementId::NamedChild(id.clone().into(), name.into());
        let hovered = window.use_keyed_state(child_id("hovered"), cx, |_, _| false);
        let focus = window
            .use_keyed_state(child_id("focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let height = window
            .use_keyed_state(child_id("height"), cx, |_, _| Rc::new(Cell::new(px(0.0))))
            .read(cx)
            .clone();
        let within = focus.contains_focused(window, cx);
        let shown = self.open.unwrap_or(match self.show_on {
            OverlayShowOn::Always => true,
            OverlayShowOn::Hover | OverlayShowOn::HoverOrFocus => *hovered.read(cx) || within,
            OverlayShowOn::Focus => within,
        });
        let progress = {
            let motion = &cx.tokens().motion;
            let (duration, ease) = (motion.duration.fast, motion.ease.standard);
            motion::transition(
                child_id("reveal"),
                if shown { 1.0_f32 } else { 0.0 },
                Transition::new(duration).ease(move |p| ease.ease(p)),
                window,
                cx,
            )
        };

        let scrim = (progress > 0.0).then(|| {
            let t = cx.tokens();
            // Strips slide in from their edge by their own height.
            let offset = height.get() * (1.0 - progress);
            let content = match self.scrim {
                OverlayScrim::Dark => {
                    MediaTheme::new(MediaThemeMode::Dark, self.content).into_any_element()
                }
                OverlayScrim::Light => {
                    MediaTheme::new(MediaThemeMode::Light, self.content).into_any_element()
                }
                OverlayScrim::None => self.content,
            };
            div()
                .absolute()
                .flex()
                .flex_col()
                .gap(px(t.space.s2))
                .p(px(t.space.s3))
                .opacity(progress)
                .map(|this| match self.position {
                    OverlayPosition::Fill => this.inset_0(),
                    OverlayPosition::Bottom => this.left_0().right_0().bottom(-offset),
                    OverlayPosition::Top => this.left_0().right_0().top(-offset),
                })
                // GPUI clips to the overlay's rectangle, not its rounded
                // corners, so the scrim takes the corners it touches.
                .when_some(self.radius, |this, radius| match self.position {
                    OverlayPosition::Fill => this.rounded(radius),
                    OverlayPosition::Bottom => this.rounded_b(radius),
                    OverlayPosition::Top => this.rounded_t(radius),
                })
                .map(|this| match self.align {
                    OverlayAlign::Start => this.items_start().justify_start(),
                    OverlayAlign::Center => this.items_center().justify_center(),
                    OverlayAlign::End => this.items_end().justify_start(),
                })
                .map(|this| match self.scrim {
                    OverlayScrim::Dark => this.bg(t.color.overlay.hsla()),
                    OverlayScrim::Light => this.bg(light_scrim()),
                    OverlayScrim::None => this,
                })
                .child(
                    canvas(
                        move |bounds, _, _| height.set(bounds.size.height),
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
                .child(content)
        });

        let props = [("position", self.position.astryx_name())];
        let tokens = scoped_tokens(&cx.tokens(), Component::OverlayScrim, &props, cx);
        let scrim = scrim.map(|scrim| scope(tokens, scrim));
        let container = div()
            .id(id)
            .track_focus(&focus)
            .relative()
            .overflow_hidden()
            .when_some(self.radius, |this, radius| this.rounded(radius))
            .on_hover(move |&over, _, cx| {
                hovered.update(cx, |state, cx| {
                    if *state != over {
                        *state = over;
                        cx.notify();
                    }
                });
            })
            .children(self.children)
            .children(scrim);
        let tokens = scoped_tokens(&cx.tokens(), Component::Overlay, &[], cx);
        scope(tokens, container)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_every_option() {
        let _ = Overlay::new("o", "Caption")
            .show_on(OverlayShowOn::Hover)
            .open(true)
            .scrim(OverlayScrim::Light)
            .position(OverlayPosition::Bottom)
            .align(OverlayAlign::Center)
            .radius(px(8.0))
            .child(div())
            .children([div()]);
    }

    #[test]
    fn scrim_false_is_none() {
        use super::super::AstryxValue as _;
        assert_eq!(OverlayScrim::None.astryx_name(), "false");
    }
}
