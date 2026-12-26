//! Astryx's `ClickableCard`: a card that is one navigation or action target.

use std::{cell::Cell, rc::Rc};

use asterism_tokens::{Component, Property};
use gpui::{
    AnyElement, App, ClickEvent, CursorStyle, ElementId, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement, Refineable as _, RenderOnce, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{self, div};

use super::{
    AstryxValue as _, Card, CardVariant, Elevation, SpacingStep, card::Pressable,
    citation::is_safe_url, focus::ControlFocus, focus::hover_group, selection::selected_text,
};
use crate::{aria::Aria, theme::ActiveTheme as _};

/// A card's click handler.
type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A card that acts as a single navigation or action target, as Astryx's
/// `ClickableCard`: a click anywhere on it, or Enter or Space while it has
/// focus, runs its action or opens its link. A click on a control inside
/// it (a button, a link, a field) belongs to that control and runs neither.
/// It tints on hover and press, the default variant's border emphasizes on
/// hover, and it shows the focus outline around the whole card.
///
/// ```no_run
/// # use gpui_asterism::{ClickableCard, ParentElement as _};
/// ClickableCard::new("settings", "Settings")
///     .href("https://example.com/settings")
///     .child("Manage your preferences");
/// ```
#[derive(IntoElement)]
pub struct ClickableCard {
    id: ElementId,
    label: SharedString,
    on_click: Option<ClickHandler>,
    href: Option<SharedString>,
    disabled: bool,
    variant: CardVariant,
    elevation: Elevation,
    padding: Option<SpacingStep>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl ClickableCard {
    /// A card named `label` for assistive technology.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            on_click: None,
            href: None,
            disabled: false,
            variant: CardVariant::Default,
            elevation: Elevation::None,
            padding: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Runs on a click on the card's surface, or on Enter or Space while it
    /// has focus.
    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Opens this URL on activation, after any `on_click`, unless its scheme
    /// is one Astryx blocks (`javascript:` and the like). A middle click on
    /// the card's surface opens it too.
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// A disabled card dims and ignores activation but keeps its tab stop.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: CardVariant) -> Self {
        self.variant = variant;
        self
    }

    /// The resting shadow depth, often raised to show the whole card is a
    /// target.
    #[must_use]
    pub fn elevation(mut self, elevation: Elevation) -> Self {
        self.elevation = elevation;
        self
    }

    /// Padding on every edge. Defaults to the theme's card padding.
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.padding = Some(padding);
        self
    }
}

impl Styled for ClickableCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for ClickableCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// Astryx's disabled card opacity.
const DISABLED_OPACITY: f32 = 0.5;

impl RenderOnce for ClickableCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let card_props = [
            ("variant", self.variant.astryx_name()),
            ("elevation", self.elevation.astryx_name()),
        ];
        let corners = t
            .component(Component::Card, &card_props)
            .edges(Property::BorderRadius)
            .unwrap_or([t.radius.container; 4]);
        // A disabled card keeps its tab stop and its outline.
        let focus = ControlFocus::new(&self.id, false, window, cx);
        // Whether the press that a click ends began on a control inside the
        // card: GPUI's focusable elements claim a press (`prevent_default`)
        // before the card's own listener sees it, as Astryx's
        // `hasInteractiveAncestor` finds the control the target sits in.
        let nested = window
            .use_keyed_state((self.id.clone(), "nested-press"), cx, |_, _| {
                Rc::new(Cell::new(false))
            })
            .read(cx)
            .clone();
        let group = hover_group("clickable-card", &self.id);
        let enabled = !self.disabled;
        let activate: ClickHandler = {
            let (on_click, href) = (self.on_click.clone(), self.href.clone());
            Rc::new(move |event, window, cx| {
                if let Some(on_click) = &on_click {
                    on_click(event, window, cx);
                }
                if let Some(href) = href.as_deref().filter(|href| is_safe_url(href)) {
                    cx.open_url(href);
                }
            })
        };
        // The card's tab stop, which assistive technology names and
        // announces as a button, or a link with an `href` (Astryx's
        // visually hidden `<button>` or `<a>`).
        let action = mirror::Button::new((self.id.clone(), "action"))
            .track_focus(&focus.handle)
            .absolute()
            .top_0()
            .left_0()
            .size(px(1.0))
            .overflow_hidden()
            .accessibility_label(self.label.clone())
            .when(self.href.is_some(), |this| this.role(gpui::Role::Link))
            .when(!enabled, Aria::aria_disabled)
            .when(enabled, |this| {
                let activate = activate.clone();
                this.on_click(move |event, window, cx| activate(event, window, cx))
            });
        let card = Card::new()
            .variant(self.variant)
            .elevation(self.elevation)
            .when_some(self.padding, Card::padding)
            .flex_grow(1.0)
            .pressable(Pressable {
                group: group.clone(),
                tinted: enabled,
                target: (
                    Component::ClickableCard,
                    vec![("variant", self.variant.astryx_name())],
                ),
                emphasize_border: true,
                inherit_radius: false,
            })
            .children(self.children);
        let href = self.href.clone();
        div()
            .id(self.id.clone())
            .group(group)
            .relative()
            .flex()
            .flex_col()
            .when(enabled, |this| {
                let pressed = nested.clone();
                this.cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, move |_, window, _| {
                        pressed.set(window.default_prevented());
                    })
                    .on_click(move |event, window, cx| {
                        if !nested.get() && !selected_text(event, window, cx) {
                            activate(event, window, cx);
                        }
                    })
                    .when_some(href, |this, href| {
                        this.on_aux_click(move |event, _, cx| {
                            if event.is_middle_click() && is_safe_url(&href) {
                                cx.open_url(&href);
                            }
                        })
                    })
            })
            .when(self.disabled, |this| this.opacity(DISABLED_OPACITY))
            // First, so it is the card's tab stop ahead of any control inside.
            .child(action)
            .child(card)
            .children(focus.ring_edges(&t, t.focus.outline_color, corners, [0.0; 4]))
            .map(|mut this| {
                this.style().refine(&self.style);
                this
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clickable_card_builder() {
        let card = ClickableCard::new("c", "Settings")
            .href("https://example.com")
            .on_click(|_, _, _| {})
            .disabled(true)
            .variant(CardVariant::Muted)
            .elevation(Elevation::Low)
            .padding(SpacingStep::S2)
            .child("content");
        assert_eq!(card.label.as_ref(), "Settings");
        assert_eq!(card.href.as_deref(), Some("https://example.com"));
        assert!(card.on_click.is_some());
        assert!(card.disabled);
        assert_eq!(card.variant, CardVariant::Muted);
        assert_eq!(card.elevation, Elevation::Low);
        assert_eq!(card.padding, Some(SpacingStep::S2));
        assert_eq!(card.children.len(), 1);
    }
}
