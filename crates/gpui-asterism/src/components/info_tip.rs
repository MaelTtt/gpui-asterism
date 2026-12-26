//! Astryx's `InfoTip`: a small "i" button that reveals help in a tooltip
//! (`InfoTip/InfoTip.tsx`). Fields put one after their label
//! (`labelTooltip`).

use gpui::{
    AnyElement, App, Context, ElementId, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, prelude::FluentBuilder as _, px,
};

use crate::mirror;

use super::{
    Tooltip, astryx_values,
    focus::is_focus_visible,
    icon::{Glyph, current_color_icon},
};
use crate::{
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The size of an [`InfoTip`]'s icon, as Astryx's `IconSize`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InfoTipSize {
    /// 0.75rem (12 pixels).
    Xsm,
    /// 1rem (16 pixels).
    #[default]
    Sm,
    /// 1.25rem (20 pixels).
    Md,
    /// 1.5rem (24 pixels).
    Lg,
}

astryx_values!(InfoTipSize { Xsm => "xsm", Sm => "sm", Md => "md", Lg => "lg" });

impl InfoTipSize {
    /// The icon's side in rems (`Icon/IconSize.stylex.ts`).
    fn rems(self) -> f32 {
        match self {
            Self::Xsm => 0.75,
            Self::Sm => 1.0,
            Self::Md => 1.25,
            Self::Lg => 1.5,
        }
    }
}

/// An info icon that reveals help, as Astryx's `InfoTip`: a round button
/// with the theme's `info` icon in the secondary icon color, primary on
/// hover.
///
/// Hovering it or giving it keyboard focus previews the help in a
/// [`Tooltip`]. A click, Enter or Space pins the help open (the button
/// reports itself expanded) until Escape, a second press, a press outside
/// or focus leaving. Use it beside labels, values and metrics for short,
/// non-interactive help; essential information belongs inline.
///
/// ```no_run
/// # use gpui_asterism::*;
/// InfoTip::new("churn", Text::new("Customers who left this month"))
///     .label("About churn");
/// ```
#[derive(IntoElement)]
pub struct InfoTip {
    id: ElementId,
    content: AnyElement,
    label: Option<SharedString>,
    size: InfoTipSize,
    hidden_until_focus: bool,
}

impl InfoTip {
    /// An info button revealing `content`, typically a short string.
    pub fn new(id: impl Into<ElementId>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            content: content.into_any_element(),
            label: None,
            size: InfoTipSize::default(),
            hidden_until_focus: false,
        }
    }

    /// The button's accessible name: a translated "More information" by
    /// default. Name what the help is about when that is too generic.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The icon's size: `sm` (16 pixels) by default.
    #[must_use]
    pub fn size(mut self, size: InfoTipSize) -> Self {
        self.size = size;
        self
    }

    /// Takes no room and shows nothing until it has keyboard focus, as a
    /// hidden field label's info button (`FieldLabel`'s `infoTipHidden`):
    /// still a Tab stop, it then moves into flow at the start of its row.
    #[must_use]
    pub(crate) fn hidden_until_focus(mut self, hidden: bool) -> Self {
        self.hidden_until_focus = hidden;
        self
    }
}

/// Whether a press pinned the help, across frames.
struct InfoTipState {
    pinned: bool,
    /// Bumped by every close, which hides a preview too.
    dismissals: u64,
    focus: FocusHandle,
    _blur: Subscription,
}

impl InfoTipState {
    fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let focus = cx.focus_handle();
        // Focus leaving the button ends the pin.
        let blur = cx.on_focus_out(&focus, window, |this, _, _, cx| this.close(cx));
        Self {
            pinned: false,
            dismissals: 0,
            focus,
            _blur: blur,
        }
    }

    /// A press pins the help, and the next one closes it.
    fn toggle(&mut self, cx: &mut Context<'_, Self>) {
        if self.pinned {
            self.close(cx);
        } else {
            self.pinned = true;
            cx.notify();
        }
    }

    /// Ends a pin: a second press, Escape, a press outside, focus leaving.
    fn close(&mut self, cx: &mut Context<'_, Self>) {
        if self.pinned {
            self.pinned = false;
            self.dismissals += 1;
            cx.notify();
        }
    }
}

impl RenderOnce for InfoTip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, InfoTipState::new);
        let (pinned, dismissals, focus) = {
            let state = state.read(cx);
            (state.pinned, state.dismissals, state.focus.clone())
        };
        let focus_visible = is_focus_visible(&focus, window);
        let label = self
            .label
            .unwrap_or_else(|| translate(cx, "@astryx.infoTip.label", &[]));
        let t = cx.tokens();
        let side = self.size.rems() * f32::from(window.rem_size());
        let hover = t.color.icon_primary.hsla();
        let ring = t.focus.outline_color.hsla();
        let outset = t.focus.outline_offset + t.focus.outline_width;
        let info = Glyph::Info.of(cx.theme().astryx().icons);

        let button = mirror::Button::new((self.id.clone(), "button"))
            .track_focus(&focus)
            .accessibility_label(label)
            .aria_expanded(pinned)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .p(px(t.space.s0_5))
            .rounded(px(t.radius.full))
            .text_color(t.color.icon_secondary.hsla())
            .hover(move |s| s.text_color(hover))
            .cursor_pointer()
            .on_click(window.listener_for(&state, |state, _, _, cx| {
                // The press stops at the button: a clickable row or card
                // around it does nothing.
                cx.stop_propagation();
                state.toggle(cx);
            }))
            .on_mouse_down_out(window.listener_for(&state, |state, _, _, cx| state.close(cx)))
            .child(current_color_icon(info, side, 0.0))
            .when(focus_visible, |this| {
                this.child(
                    crate::mirror::div()
                        .absolute()
                        .top(px(-outset))
                        .left(px(-outset))
                        .right(px(-outset))
                        .bottom(px(-outset))
                        .rounded(px(t.radius.full))
                        .border(px(t.focus.outline_width))
                        .border_color(ring),
                )
            });

        let hidden = self.hidden_until_focus;
        let sizing = gpui::StyleRefinement::default().flex_none();
        let sizing = if hidden { sizing.self_start() } else { sizing };
        let tip = Tooltip::new((self.id, "tooltip"), button)
            .content(self.content)
            .press_hides(false)
            .dismissals(dismissals)
            .when(pinned, |tooltip| tooltip.open(true))
            // Escape on the pinned help asks it to close; the tooltip
            // consumes the press, so an enclosing dialog stays open.
            .on_open_change(window.listener_for(&state, |state, open: &bool, _, cx| {
                if !*open {
                    state.close(cx);
                }
            }))
            .trigger_style(sizing);
        if hidden && !focus_visible {
            crate::mirror::div()
                .absolute()
                .size_0()
                .overflow_hidden()
                .child(tip)
                .into_any_element()
        } else {
            tip.into_any_element()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let tip = InfoTip::new("help", "Editors can change this field")
            .label("About permissions")
            .size(InfoTipSize::Lg);
        assert_eq!(tip.label.as_deref(), Some("About permissions"));
        assert_eq!(tip.size, InfoTipSize::Lg);
    }

    #[test]
    fn defaults_follow_astryx() {
        let tip = InfoTip::new("help", "Help");
        assert_eq!(tip.label, None);
        assert_eq!(tip.size, InfoTipSize::Sm);
        assert_eq!(InfoTipSize::Xsm.rems() * 16.0, 12.0);
        assert_eq!(InfoTipSize::Lg.rems() * 16.0, 24.0);
    }
}
