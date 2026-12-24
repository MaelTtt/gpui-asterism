use std::{ops::Range, rc::Rc};

use asterism_tokens::Color;
use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window,
};

use crate::mirror::div;

use crate::{
    components::{
        Badge, BadgeVariant,
        markdown::chips::{ChipText, text_with_chips},
    },
    fade::Fade,
};

type Render = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

#[derive(Clone)]
enum TokenContent {
    Badge {
        label: SharedString,
        variant: BadgeVariant,
        icon: Option<Render>,
    },
    Custom(Render),
}

/// A piece of a message's text that shows as a chip: a person mentioned, a
/// command. The same token serves a composer's input, where it is one unit to
/// the caret, and [`ChatTokenizedText`], which shows it in a message sent.
#[derive(Clone)]
pub struct ChatComposerToken {
    value: SharedString,
    content: TokenContent,
}

impl ChatComposerToken {
    /// A token that stands for `value` in the message's text and shows as a
    /// [`Badge`] with `label`.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            content: TokenContent::Badge {
                label: label.into(),
                variant: BadgeVariant::default(),
                icon: None,
            },
        }
    }

    /// A token that stands for `value` and shows as what `render` makes, for
    /// a tooltip, a hover card or anything past a badge.
    pub fn custom<E: IntoElement>(
        value: impl Into<SharedString>,
        render: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        Self {
            value: value.into(),
            content: TokenContent::Custom(Rc::new(move |window, cx| {
                render(window, cx).into_any_element()
            })),
        }
    }

    /// The badge's color. A [`custom`](Self::custom) token has none.
    #[must_use]
    pub fn variant(mut self, color: BadgeVariant) -> Self {
        if let TokenContent::Badge { variant, .. } = &mut self.content {
            *variant = color;
        }
        self
    }

    /// Drawn before the badge's label, made anew wherever the token shows. A
    /// [`custom`](Self::custom) token has none.
    #[must_use]
    pub fn icon<E: IntoElement>(
        mut self,
        render: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        if let TokenContent::Badge { icon, .. } = &mut self.content {
            *icon = Some(Rc::new(move |window, cx| {
                render(window, cx).into_any_element()
            }));
        }
        self
    }

    /// What it stands for in the message's text.
    #[must_use]
    pub fn value(&self) -> &SharedString {
        &self.value
    }

    /// What it reads and copies as: its badge's label, or its value when the
    /// caller draws it.
    pub(super) fn text(&self) -> &SharedString {
        match &self.content {
            TokenContent::Badge { label, .. } => label,
            TokenContent::Custom(_) => &self.value,
        }
    }

    pub(super) fn is_badge(&self) -> bool {
        matches!(self.content, TokenContent::Badge { .. })
    }

    /// Draws it, in the faded group `fade` if there is one.
    pub(super) fn render(
        &self,
        fade: Option<Fade>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let faded = |element: AnyElement| match fade {
            Some(fade) => div()
                .opacity(fade.opacity)
                .child(element)
                .into_any_element(),
            None => element,
        };
        match &self.content {
            TokenContent::Badge {
                label,
                variant,
                icon,
            } => {
                let badge = Badge::new(label.clone())
                    .variant(*variant)
                    .faded(fade.map(|fade| (fade, Color::rgba(0))));
                match icon {
                    Some(icon) => badge.icon(faded(icon(window, cx))),
                    None => badge,
                }
                .into_any_element()
            }
            TokenContent::Custom(render) => faded(render(window, cx)),
        }
    }
}

/// A message's text with its tokens as chips in the line, set in the text
/// style around it.
///
/// Each token's value is found in the text as it is written, and where two
/// start at the same place, the first one given wins. A token without a value
/// is ignored.
#[derive(IntoElement)]
pub struct ChatTokenizedText {
    id: ElementId,
    text: SharedString,
    tokens: Vec<ChatComposerToken>,
}

impl ChatTokenizedText {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            tokens: Vec::new(),
        }
    }

    /// The tokens to look for in the text.
    #[must_use]
    pub fn tokens(mut self, tokens: impl IntoIterator<Item = ChatComposerToken>) -> Self {
        self.tokens = tokens.into_iter().collect();
        self
    }
}

/// Where `tokens` are in `text`, in order, each with its place among them.
fn matches(text: &str, tokens: &[ChatComposerToken]) -> Vec<(Range<usize>, usize)> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(next) = text[at..].chars().next() {
        let value = tokens
            .iter()
            .map(|token| token.value.as_ref())
            .find(|value| !value.is_empty() && text[at..].starts_with(value));
        let Some(value) = value else {
            at += next.len_utf8();
            continue;
        };
        // Of tokens with one value, Astryx shows the last.
        if let Some(ix) = tokens.iter().rposition(|t| t.value.as_ref() == value) {
            found.push((at..at + value.len(), ix));
        }
        at += value.len();
    }
    found
}

impl RenderOnce for ChatTokenizedText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let text = |range: Range<usize>| ChipText::Text(self.text[range].to_owned().into());
        let mut parts = Vec::new();
        let mut at = 0;
        for (range, ix) in matches(&self.text, &self.tokens) {
            if range.start > at {
                parts.push(text(at..range.start));
            }
            let token = &self.tokens[ix];
            parts.push(ChipText::Chip(
                token.render(None, window, cx),
                token.text().clone(),
            ));
            at = range.end;
        }
        if at < self.text.len() {
            parts.push(text(at..self.text.len()));
        }
        text_with_chips(self.id, parts, window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found<'a>(text: &'a str, tokens: &[ChatComposerToken]) -> Vec<(&'a str, usize)> {
        matches(text, tokens)
            .into_iter()
            .map(|(range, ix)| (&text[range], ix))
            .collect()
    }

    #[test]
    fn tokens_are_found_as_written() {
        let tokens = [
            ChatComposerToken::new("@ada", "Ada"),
            ChatComposerToken::new("/a.b*", "Command"),
        ];
        assert_eq!(
            found("é @ada runs /a.b* not /axb", &tokens),
            [("@ada", 0), ("/a.b*", 1)]
        );
        assert_eq!(found("@ada@ada", &tokens), [("@ada", 0), ("@ada", 0)]);
        assert_eq!(found("", &tokens), []);
    }

    #[test]
    fn the_first_token_given_wins_where_two_start() {
        let short = ChatComposerToken::new("@ada", "Ada");
        let long = ChatComposerToken::new("@adam", "Adam");
        assert_eq!(
            found("@adam", &[short.clone(), long.clone()]),
            [("@ada", 0)]
        );
        assert_eq!(found("@adam", &[long, short]), [("@adam", 0)]);
    }

    #[test]
    fn a_token_without_a_value_is_ignored_and_the_last_of_one_value_shows() {
        let tokens = [
            ChatComposerToken::new("", "Nothing"),
            ChatComposerToken::new("@ada", "First"),
            ChatComposerToken::new("@ada", "Last"),
        ];
        assert_eq!(found("hi @ada", &tokens), [("@ada", 2)]);
    }

    #[test]
    fn a_token_reads_as_its_label_or_its_value() {
        let badge = ChatComposerToken::new("@ada", "Ada").variant(BadgeVariant::Blue);
        assert_eq!(badge.text().as_ref(), "Ada");
        assert_eq!(badge.value().as_ref(), "@ada");
        let custom = ChatComposerToken::custom("/run", |_, _| "Run").variant(BadgeVariant::Blue);
        assert_eq!(custom.text().as_ref(), "/run");
    }
}
