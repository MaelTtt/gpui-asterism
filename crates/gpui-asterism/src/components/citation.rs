//! Astryx's `Citation`: a reference to a source, as a chip or a number.

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ObjectFit, ParentElement as _, RenderOnce, Role, SharedString, Styled as _, StyledImage as _,
    Window, img, prelude::FluentBuilder as _, px,
};

use crate::mirror::{self, div};

use super::{
    AstryxValue as _, astryx_values, focus::ControlFocus, truncate::truncated_line,
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    i18n::{MessageArg, translate},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// How a [`Citation`] shows its source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CitationVariant {
    /// A chip with the source's title, and its icon before it.
    #[default]
    Label,
    /// A compact numbered badge raised like a footnote mark.
    Number,
}

astryx_values!(CitationVariant { Label => "label", Number => "number" });

/// A reference to a source, as Astryx's `Citation`: a chip showing the
/// source's title (with an icon or image before it), or a numbered badge.
/// With a URL it opens the source with the platform; Astryx's blocked
/// schemes (`javascript:`, `vbscript:`, `data:text/html`) leave it inert.
/// It is named "Citation {number}: {title}" for screen readers.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Citation::new("annual-report", 1)
///     .title("Annual report")
///     .url("https://example.com/report");
/// ```
#[derive(IntoElement)]
pub struct Citation {
    id: ElementId,
    number: u32,
    title: Option<SharedString>,
    url: Option<SharedString>,
    icon: Option<AnyElement>,
    src: Option<SharedString>,
    variant: CitationVariant,
}

impl Citation {
    pub fn new(id: impl Into<ElementId>, number: u32) -> Self {
        Self {
            id: id.into(),
            number,
            title: None,
            url: None,
            icon: None,
            src: None,
            variant: CitationVariant::default(),
        }
    }

    /// The source's title, which the chip shows (the number by default).
    #[must_use]
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The source's address, opened with the platform on a click.
    #[must_use]
    pub fn url(mut self, url: impl Into<SharedString>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// An icon in the chip's circle, before the title. Wins over
    /// [`src`](Self::src).
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// An image (a favicon or logo) in the chip's circle, before the title.
    #[must_use]
    pub fn src(mut self, src: impl Into<SharedString>) -> Self {
        self.src = Some(src.into());
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: CitationVariant) -> Self {
        self.variant = variant;
        self
    }
}

/// Astryx's `isSafeUrl`: every URL but a blocked scheme, compared without
/// control characters, in lowercase and without spaces after the colon.
pub(crate) fn is_safe_url(url: &str) -> bool {
    let normalized: String = url.chars().filter(|c| !c.is_ascii_control()).collect();
    let lower = normalized.trim().to_lowercase();
    let lower = match lower.split_once(':') {
        Some((scheme, rest))
            if !scheme.is_empty()
                && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c)) =>
        {
            format!("{scheme}:{}", rest.trim_start_matches(' '))
        }
        _ => lower,
    };
    !(lower.starts_with("javascript:")
        || lower.starts_with("vbscript:")
        || lower.starts_with("data:text/html"))
}

/// Opens a component's `href`, unless its scheme is blocked, as Astryx's
/// `useLinkComponent` drops such a destination.
pub(crate) fn open_href(href: &str, cx: &App) {
    if is_safe_url(href) {
        cx.open_url(href);
    }
}

impl RenderOnce for Citation {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base_tokens = cx.tokens();
        let props = [("variant", self.variant.astryx_name())];
        let scoped = scoped_tokens(&base_tokens, Component::Citation, &props, cx);
        let t = scoped.clone().unwrap_or(base_tokens);
        let c = &t.color;
        let href = self.url.filter(|url| is_safe_url(url));
        let linked = href.is_some();
        let title = self.title.unwrap_or_else(|| self.number.to_string().into());
        let name = translate(
            cx,
            "@astryx.citation.label",
            &[
                ("number", MessageArg::from(self.number)),
                ("title", MessageArg::from(title.clone())),
            ],
        );
        let focus = linked.then(|| ControlFocus::new(&self.id, false, window, cx));
        let theme = cx.theme();
        let hover_bg = c.overlay_hover.hsla();
        let line_height = t.text.supporting.line_height();
        let shell = mirror::Button::new(self.id.clone())
            .when_some(focus.as_ref(), |this, focus| {
                this.track_focus(&focus.handle)
            })
            .when(!linked, |this| this.disabled(true))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .font_stack(theme.body_font())
            .type_style(&t.text.supporting)
            .text_color(c.text_secondary.hsla())
            .role(if linked { Role::Link } else { Role::Group })
            .accessibility_label(name)
            .when_some(href, |this, href| {
                this.cursor(CursorStyle::PointingHand)
                    .on_click(move |_, _, cx| cx.open_url(&href))
            });
        let element = match self.variant {
            CitationVariant::Number => shell
                .justify_center()
                .min_w(px(t.space.s5))
                .h(px(t
                    .space
                    .s5
                    .max(line_height.min(1.5 * t.text.supporting.size))))
                .px(px(t.space.s1))
                .rounded(px(t.radius.full))
                .font_weight(FontWeight(t.font.weight.semibold))
                .bg(c.accent_muted.hsla())
                .when(linked, |this| this.hover(move |s| s.bg(hover_bg)))
                .child(wrapped_text(self.number.to_string()))
                .children(
                    focus
                        .as_ref()
                        .and_then(|f| f.ring(&t, t.focus.outline_color, t.radius.full, 0.0)),
                ),
            CitationVariant::Label => {
                let side = t.space.s4;
                let picture = match (self.icon, self.src) {
                    (Some(icon), _) => Some(icon),
                    (None, Some(src)) => Some(
                        img(src)
                            .size(px(t.space.s3))
                            .object_fit(ObjectFit::Fill)
                            .into_any_element(),
                    ),
                    (None, None) => None,
                };
                let has_picture = picture.is_some();
                let primary = c.text_primary.hsla();
                let radius = t.radius.element;
                shell
                    .gap(px(t.space.s1))
                    .h(px(t.space.s5.max(line_height)))
                    .max_w(px(15.0 * t.text.supporting.size))
                    .overflow_hidden()
                    .ml(px(t.space.s0_5))
                    .pl(px(if has_picture {
                        t.space.s0_5
                    } else {
                        t.space.s2
                    }))
                    .pr(px(t.space.s2))
                    .rounded(px(radius))
                    .border(px(t.size.border_width))
                    .border_color(c.border.hsla())
                    .when(linked, |this| {
                        this.hover(move |s| s.bg(hover_bg).text_color(primary))
                    })
                    .when_some(picture, |this, picture| {
                        this.child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size(px(side))
                                .rounded(px(t.radius.full))
                                .bg(c.background_surface.hsla())
                                .border(px(t.size.border_width))
                                .border_color(c.border.hsla())
                                .overflow_hidden()
                                .child(picture),
                        )
                    })
                    .child(div().min_w_0().child(truncated_line(title)))
                    .children(focus.as_ref().and_then(|f| {
                        f.ring(&t, t.focus.outline_color, radius, t.size.border_width)
                    }))
            }
        };
        scope(scoped, element)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_source_and_variant() {
        let citation = Citation::new("c", 2)
            .title("Annual report")
            .url("https://example.com")
            .src("https://example.com/favicon.png")
            .variant(CitationVariant::Number);
        assert_eq!(citation.number, 2);
        assert_eq!(citation.title.as_deref(), Some("Annual report"));
        assert_eq!(citation.url.as_deref(), Some("https://example.com"));
        assert_eq!(citation.variant, CitationVariant::Number);
    }

    #[test]
    fn blocked_schemes_are_not_safe() {
        assert!(is_safe_url("https://example.com"));
        assert!(is_safe_url("/relative/path"));
        assert!(is_safe_url("mailto:someone@example.com"));
        assert!(!is_safe_url("javascript:alert(1)"));
        assert!(!is_safe_url(" JavaScript:alert(1)"));
        assert!(!is_safe_url("java\tscript:alert(1)"));
        assert!(!is_safe_url("data: text/html,<p>"));
        assert!(!is_safe_url("vbscript:msgbox"));
    }
}
