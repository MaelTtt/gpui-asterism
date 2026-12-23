use asterism_tokens::{Component, Property, TypeStyle};
use gpui::{
    AnyElement, App, Font, FontFeatures, FontStyle, FontWeight, IntoElement, ParentElement as _,
    Refineable as _, RenderOnce, SharedString, StyleRefinement, Styled, TextRun, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::{
    AsterismStyled as _,
    theme::{ActiveTheme as _, ColorExt as _, FontStack},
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
        let font = cx.theme().body_font().clone();
        let title = lines(self.title, &font, &title_type, window);
        let description = self
            .description
            .map(|d| lines(d, &font, &description_type, window));
        // Wrapped text fills the text group to its widest, as in Chrome.
        let wrapped = title.len() > 1 || description.as_ref().is_some_and(|d| d.len() > 1);
        let (gap, block, inline) = if compact {
            (t.space.s2, t.space.s4, t.space.s4)
        } else {
            (t.space.s4, t.space.s8, t.space.s6)
        };

        let mut root = div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(gap))
            .py(px(block))
            .px(px(inline))
            .font_stack(&font)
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
                    .max_w(px(MAX_TEXT_WIDTH))
                    .when(wrapped, |this| this.w(px(MAX_TEXT_WIDTH)).max_w_full())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .type_style(&title_type)
                            .text_color(title_color.hsla())
                            .children(title.into_iter().map(|line| div().child(line))),
                    )
                    .when_some(description, |this, description| {
                        this.child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .type_style(&description_type)
                                .font_weight(FontWeight(t.font.weight.normal))
                                .text_color(c.text_secondary.hsla())
                                .children(description.into_iter().map(|line| div().child(line))),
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

/// `text` broken into lines as the text group wraps it, each without the
/// space it broke at. Each line is its own box, centered by the column: GPUI
/// centers a wrapped line with the space it broke at (`aligned_origin_x`),
/// half a space left of where Chrome centers it. A container narrower than
/// the text group wraps a line again, without that correction.
fn lines(
    text: SharedString,
    font: &FontStack,
    style: &TypeStyle,
    window: &Window,
) -> Vec<SharedString> {
    let run = TextRun {
        len: text.len(),
        font: Font {
            family: font.family.clone(),
            features: FontFeatures::default(),
            fallbacks: Some(font.fallbacks.clone()),
            weight: FontWeight(style.weight),
            style: FontStyle::Normal,
        },
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let Ok(shaped) = window.text_system().shape_text(
        text.clone(),
        px(style.size),
        &[run],
        Some(px(MAX_TEXT_WIDTH)),
        None,
    ) else {
        return vec![text];
    };
    let mut lines = Vec::new();
    for line in &shaped {
        let layout = &line.unwrapped_layout;
        let mut start = 0;
        for boundary in line.wrap_boundaries() {
            let end = layout.runs[boundary.run_ix].glyphs[boundary.glyph_ix].index;
            lines.push(SharedString::from(
                line.text[start..end].trim_end().to_string(),
            ));
            start = end;
        }
        lines.push(SharedString::from(line.text[start..].to_string()));
    }
    lines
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
