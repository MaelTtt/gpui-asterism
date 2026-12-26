//! What a group faded with CSS `opacity` shows, which GPUI cannot composite.
//!
//! Astryx fades a disabled control with `opacity: 0.5` on the whole control:
//! the browser paints it and then fades the result, so a thumb, checkmark or
//! label covers what lies under it in the control and shows half-way to the
//! page behind. GPUI fades each primitive on its own, so the faded fill under
//! a faded thumb shows through it. A [`Fade`] gives the color to paint
//! instead: for the bottom layer its own color faded, and for a layer over
//! others the opaque color the browser shows, worked out over the
//! [backdrop](current_backdrop). Both are exact, antialiased edges included,
//! as long as the backdrop is the opaque color behind the control.
//!
//! The backdrop is the page color unless a container publishes its own (a
//! Card publishes its background to its children, an app its own with
//! [`on_background`]).

use std::cell::RefCell;

use asterism_tokens::Color;
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, Fill, GlobalElementId, Hsla, InspectorElementId,
    IntoElement, LayoutId, Pixels, Rgba, StyleRefinement, Window,
};

use crate::theme::{ActiveTheme as _, ColorExt as _};

/// A group faded to `opacity` over the opaque `backdrop`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fade {
    pub opacity: f32,
    pub backdrop: Color,
}

impl Fade {
    /// A group faded to `opacity` over the current backdrop.
    pub(crate) fn new(opacity: f32, cx: &App) -> Self {
        Self {
            opacity,
            backdrop: current_backdrop(cx),
        }
    }

    /// What to paint for `color`, the bottom layer of the group.
    pub(crate) fn color(&self, color: Color) -> Color {
        if color.a == 255 && self.backdrop.a == 255 {
            self.backdrop.mix(color, self.opacity)
        } else {
            color.with_alpha_factor(self.opacity)
        }
    }

    /// What to paint for `color` laid over `under` in the group, over the
    /// bottom layer painted with [`Fade::color`].
    pub(crate) fn over(&self, color: Color, under: Color) -> Color {
        if under.a == 0 || color.a == 0 {
            return self.color(color);
        }
        // The group shows `color` over `under` there, faded over the
        // backdrop: opaque, so it covers the faded layers under it.
        color
            .over(under)
            .with_alpha_factor(self.opacity)
            .over(self.backdrop)
    }
}

/// What a layer paints when it may be in the faded group `fade`.
pub(crate) fn shown(fade: Option<Fade>, color: Color, under: Color) -> Color {
    fade.map_or(color, |fade| fade.over(color, under))
}

#[derive(Default)]
struct Backdrops {
    stack: RefCell<Vec<Color>>,
}

impl gpui::Global for Backdrops {}

/// The opaque color behind the component rendering now.
pub(crate) fn current_backdrop(cx: &App) -> Color {
    cx.try_global::<Backdrops>()
        .and_then(|backdrops| backdrops.stack.borrow().last().copied())
        .unwrap_or_else(|| cx.tokens().color.background_body)
}

/// Tells the components in `child` that `background` is painted behind them.
///
/// Some components fade into what they lie on: a disabled control, the edges
/// of a [`Carousel`](crate::Carousel), the end of a
/// [`ChatLayout`](crate::ChatLayout). They take the page's color, or that of
/// the [`Card`](crate::Card), [`Section`](crate::Section) or other Astryx
/// surface around them. An element an app paints itself needs this, which
/// adds nothing to the layout:
///
/// ```
/// # use gpui_asterism::*;
/// fn panel(cx: &App) -> impl IntoElement {
///     let color = cx.tokens().color.background_muted;
///     div()
///         .bg(color.hsla())
///         .child(on_background(color, Switch::new("sync", "Sync").disabled(true)))
/// }
/// ```
///
/// A translucent `background` counts as painted over the one around it.
pub fn on_background(background: Color, child: impl IntoElement) -> AnyElement {
    Scoped {
        backdrop: Backdrop::Over(background),
        child: child.into_any_element(),
    }
    .into_any_element()
}

/// What a surface shows behind its children: the background the app gave it
/// in `style`, else its own.
pub(crate) fn surface(style: &StyleRefinement, own: Option<Color>) -> Option<Color> {
    let given = style.background.as_ref().and_then(|fill| {
        let Fill::Color(background) = fill;
        background.as_solid()
    });
    given.map(color_of).or(own)
}

fn color_of(color: Hsla) -> Color {
    let Rgba { r, g, b, a } = color.into();
    let channel = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
    Color {
        r: channel(r),
        g: channel(g),
        b: channel(b),
        a: channel(a),
    }
}

/// Wraps `child` so the components in it paint over `background` (over the
/// backdrop around it when translucent). It adds no layout node.
pub(crate) fn publish_backdrop(background: Color, child: impl IntoElement, cx: &App) -> AnyElement {
    Scoped {
        backdrop: Backdrop::Is(background.over(current_backdrop(cx))),
        child: child.into_any_element(),
    }
    .into_any_element()
}

/// Wraps `child`, which lies over a picture: no one color is behind it, so
/// what fades in it lets the picture through.
pub(crate) fn publish_picture(child: impl IntoElement) -> AnyElement {
    Scoped {
        backdrop: Backdrop::Is(Color::rgba(0)),
        child: child.into_any_element(),
    }
    .into_any_element()
}

enum Backdrop {
    Is(Color),
    /// Painted over the one around it, which an app's nested elements only
    /// have once they are laid out.
    Over(Color),
}

struct Scoped {
    backdrop: Backdrop,
    child: AnyElement,
}

impl Element for Scoped {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    // GPUI renders a component while laying out its element, so the
    // backdrop needs to be current only then.
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let backdrop = match self.backdrop {
            Backdrop::Is(color) => color,
            Backdrop::Over(color) => color.over(current_backdrop(cx)),
        };
        cx.default_global::<Backdrops>()
            .stack
            .borrow_mut()
            .push(backdrop);
        let layout_id = self.child.request_layout(window, cx);
        cx.global::<Backdrops>().stack.borrow_mut().pop();
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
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

#[cfg(test)]
mod tests {
    use super::*;

    const FADE: Fade = Fade {
        opacity: 0.5,
        backdrop: Color::rgba(0x000000FF),
    };

    #[test]
    fn the_bottom_layer_fades() {
        assert_eq!(FADE.color(Color::rgba(0xFFFFFFFF)), Color::rgba(0x808080FF));
        assert_eq!(FADE.color(Color::rgba(0x0A13171A)), Color::rgba(0x0A13170D));
    }

    #[test]
    fn a_layer_over_another_shows_what_the_group_shows() {
        // An opaque thumb over a translucent track covers it in the group.
        let thumb = Color::rgba(0xFFFFFFFF);
        assert_eq!(
            FADE.over(thumb, Color::rgba(0xFFFFFF33)),
            Color::rgba(0x808080FF)
        );
        // A translucent layer over a translucent one shows both, faded.
        let shown = FADE.over(Color::rgba(0xFFFFFF80), Color::rgba(0xFFFFFF80));
        let both = Color::rgba(0xFFFFFF80).over(Color::rgba(0xFFFFFF80));
        assert_eq!(shown, both.with_alpha_factor(0.5).over(FADE.backdrop));
        assert_eq!(FADE.over(thumb, Color::rgba(0)), FADE.color(thumb));
    }
}
