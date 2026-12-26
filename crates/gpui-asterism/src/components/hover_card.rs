//! Astryx's `HoverCard`: a card of richer content that opens next to its
//! trigger on hover or focus.

use std::time::Duration;

use gpui::{App, ElementId, IntoElement, RenderOnce, SharedString, Window};

use super::{PopoverAlignment, PopoverPlacement, Tooltip, TooltipFocusTrigger, tooltip::LayerKind};

/// Which focus opens a [`HoverCard`], as Astryx's `focusTrigger`.
pub type HoverCardFocusTrigger = TooltipFocusTrigger;

/// A card that opens next to its trigger on hover or focus, as Astryx's
/// `HoverCard`: the surface color, the container radius and the medium
/// shadow around content padded by `--spacing-3`, for previews richer than
/// a [`Tooltip`] and content the pointer can move into.
///
/// Resting the pointer on the trigger for the [`delay`](Self::delay) (300
/// ms) shows it, and focus on or inside the trigger shows it at once. It
/// stays while the pointer is over the trigger or the card, and hides the
/// [`hide_delay`](Self::hide_delay) (200 ms) after both are left or focus
/// leaves, and on Escape. Pressing the trigger leaves it as it is. With
/// [`open`](Self::open) it is controlled.
///
/// [`HoverCard::text`] makes a run of text the trigger: it takes Tab focus,
/// shows the focus outline and, by default, a dashed underline.
///
/// ```no_run
/// # use gpui_asterism::*;
/// HoverCard::text("ada", "@ada").content(
///     VStack::new()
///         .gap(SpacingStep::S1)
///         .child(Heading::new(4, "Ada Lovelace"))
///         .child(Text::new("Wrote the first program.")),
/// );
/// ```
#[derive(IntoElement)]
pub struct HoverCard {
    pub(super) inner: Tooltip,
}

impl HoverCard {
    /// A hover card on `trigger`, typically a link or a control, which
    /// keeps its own focus behavior.
    pub fn new(id: impl Into<ElementId>, trigger: impl IntoElement) -> Self {
        Self::with(Tooltip::new(id, trigger))
    }

    /// A hover card on a run of text in the surrounding font: the text takes
    /// Tab focus and is underlined with a dash (see
    /// [`hover_indication`](Self::hover_indication)).
    pub fn text(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self::with(Tooltip::text(id, text))
    }

    fn with(tooltip: Tooltip) -> Self {
        Self {
            inner: tooltip
                .kind(LayerKind::HoverCard)
                .delay(Duration::from_millis(300))
                .hide_delay(Duration::from_millis(200)),
        }
    }

    /// What the card shows. A string takes the card's text color.
    #[must_use]
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.inner = self.inner.content(content);
        self
    }

    /// Which side of the trigger it opens on: above by default. It flips to
    /// the other side when it does not fit.
    #[must_use]
    pub fn placement(mut self, placement: PopoverPlacement) -> Self {
        self.inner = self.inner.placement(placement);
        self
    }

    /// Where it lines up along the trigger's side: centered by default.
    #[must_use]
    pub fn alignment(mut self, alignment: PopoverAlignment) -> Self {
        self.inner = self.inner.alignment(alignment);
        self
    }

    /// How long the pointer rests on the trigger before it shows.
    #[must_use]
    pub fn delay(mut self, delay: Duration) -> Self {
        self.inner = self.inner.delay(delay);
        self
    }

    /// How long it stays after the pointer and focus leave: the time the
    /// pointer has to move onto the card.
    #[must_use]
    pub fn hide_delay(mut self, delay: Duration) -> Self {
        self.inner = self.inner.hide_delay(delay);
        self
    }

    /// Whether hover and focus open it (on by default). Disabling it hides
    /// an uncontrolled card.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.inner = self.inner.enabled(enabled);
        self
    }

    /// Shows the card while `open`, whatever the user does. Focus that would
    /// show a closed one, and Escape on an open one, are reported with
    /// [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.inner = self.inner.open(open);
        self
    }

    /// Opens an uncontrolled card when it first renders.
    #[must_use]
    pub fn default_open(mut self, open: bool) -> Self {
        self.inner = self.inner.default_open(open);
        self
    }

    /// Called when an uncontrolled card shows or hides, and with the state a
    /// controlled one is asked for, by reference so `cx.listener` fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.inner = self.inner.on_open_change(handler);
        self
    }

    /// Whether a [text](Self::text) trigger is underlined with a dash (on by
    /// default). Other triggers draw no underline.
    #[must_use]
    pub fn hover_indication(mut self, hover_indication: bool) -> Self {
        self.inner = self.inner.hover_indication(hover_indication);
        self
    }

    /// Which focus opens it: focus on or inside the trigger by default.
    #[must_use]
    pub fn focus_trigger(mut self, focus_trigger: HoverCardFocusTrigger) -> Self {
        self.inner = self.inner.focus_trigger(focus_trigger);
        self
    }
}

impl HoverCard {
    /// See [`Tooltip::inline_trigger`].
    #[must_use]
    pub(crate) fn inline_trigger(mut self, inline: bool) -> Self {
        self.inner = self.inner.inline_trigger(inline);
        self
    }
}

impl RenderOnce for HoverCard {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.inner
    }
}
