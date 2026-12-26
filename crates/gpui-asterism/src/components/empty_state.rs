use asterism_tokens::{Component, Property, TypeStyle};
use gpui::{
    AnyElement, App, FontWeight, IntoElement, ParentElement as _, Refineable as _, RenderOnce,
    SharedString, StyleRefinement, Styled, Window, prelude::FluentBuilder as _, px,
};

use crate::mirror::div;

use super::wrapped_text::wrapped_text;
use crate::{
    AsterismStyled as _,
    aria::read_as,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The widest the title and description run, from Astryx's
/// `EmptyState.tsx`.
const MAX_TEXT_WIDTH: f32 = 360.0;

/// What a view shows when it has nothing to show, as Astryx's
/// `EmptyState`: a centered title, with an optional icon above it, a
/// description under it and actions below.
///
/// ```no_run
/// # use gpui_asterism::*;
/// EmptyState::new("No messages")
///     .description("Messages you receive show up here.")
///     .action(Button::new("compose", "Compose"));
/// ```
#[derive(IntoElement)]
pub struct EmptyState {
    title: SharedString,
    heading_level: u8,
    description: Option<SharedString>,
    icon: Option<AnyElement>,
    actions: Vec<AnyElement>,
    compact: bool,
    style: StyleRefinement,
}

impl EmptyState {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            heading_level: 3,
            description: None,
            icon: None,
            actions: Vec::new(),
            compact: false,
            style: StyleRefinement::default(),
        }
    }

    /// Secondary text under the title.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// An icon or illustration above the title.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// Adds an action, such as a button, below the text: in a row, or a
    /// column when compact.
    #[must_use]
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// The level of the heading screen readers take the title for, from 1
    /// to 6 (3 by default): one below the heading of the section it is in.
    #[must_use]
    pub fn heading_level(mut self, level: u8) -> Self {
        self.heading_level = level.clamp(1, 6);
        self
    }

    /// Less spacing and smaller text, for a constrained area.
    #[must_use]
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }
}

impl Styled for EmptyState {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for EmptyState {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let description = self
            .description
            .map(|text| wrapped_text(text).read(window, cx));
        let t = cx.tokens();
        let c = &t.color;
        let compact = self.compact;
        let props: &[(&str, &str)] = if compact {
            &[("variant", "compact")]
        } else {
            &[]
        };
        let root_style = t.component(Component::EmptyState, props);
        let title_style = t.component(Component::EmptyStateTitle, props);
        // Astryx's description rules are read for the audit; no theme sets
        // one.
        let _ = t.component(Component::EmptyStateDescription, props);
        let title_base = if compact { t.text.label } else { t.text.large };
        let title_type = TypeStyle {
            size: title_style
                .length(Property::FontSize)
                .unwrap_or(title_base.size),
            weight: title_style
                .number(Property::FontWeight)
                .unwrap_or(t.font.weight.semibold),
            leading: title_style
                .number(Property::LineHeight)
                .unwrap_or(title_base.leading),
        };
        let title_color = title_style
            .color(Property::Color, c.text_primary)
            .unwrap_or(c.text_primary);
        let description_type = if compact {
            t.text.supporting
        } else {
            t.text.body
        };
        let (gap, block, inline) = if compact {
            (t.space.s2, t.space.s4, t.space.s4)
        } else {
            (t.space.s4, t.space.s8, t.space.s6)
        };

        let title = read_as(
            div()
                .type_style(&title_type)
                .text_color(title_color.hsla())
                .child(wrapped_text(self.title.clone())),
            &self.title,
            Some(self.heading_level),
            window,
            cx,
        );
        let mut root = div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(gap))
            .py(px(block))
            .px(px(inline))
            .font_stack(cx.theme().body_font())
            .when_some(
                root_style.color(Property::BackgroundColor, c.text_primary),
                |this, bg| this.bg(bg.hsla()),
            )
            .when_some(self.icon, |this, icon| this.child(div().child(icon)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .text_center()
                    .max_w(px(MAX_TEXT_WIDTH))
                    .child(title)
                    .when_some(description, |this, description| {
                        this.child(
                            div()
                                .type_style(&description_type)
                                .font_weight(FontWeight(t.font.weight.normal))
                                .text_color(c.text_secondary.hsla())
                                .child(description),
                        )
                    }),
            )
            .when(!self.actions.is_empty(), |this| {
                this.child(
                    div()
                        .flex()
                        .when(compact, |this| this.flex_col())
                        .items_center()
                        .gap(px(t.space.s2))
                        .mt(px(t.space.s1))
                        .children(self.actions),
                )
            });
        root.style().refine(&self.style);
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_state_builder() {
        let empty = EmptyState::new("Nothing")
            .description("Add one")
            .icon(div())
            .action(div())
            .action(div())
            .compact(true);
        assert_eq!(empty.description.as_deref(), Some("Add one"));
        assert!(empty.icon.is_some());
        assert_eq!(empty.actions.len(), 2);
        assert!(empty.compact);
    }
}
