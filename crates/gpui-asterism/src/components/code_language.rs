//! What a `CodeBlock` colors its code by: a language Astryx has a grammar
//! for, or one of the app's (`createCodeLanguage` in Astryx's
//! `CodeBlock/grammar.ts`).

use std::{any::TypeId, ops::Range, rc::Rc, sync::Arc};

use gpui::SharedString;

use super::code_tokens::{TokenKind, tokenize};

type Tokens = Vec<(Range<usize>, TokenKind)>;

/// The language of a [`CodeBlock`](crate::CodeBlock): a name, for one of
/// those it knows, or a language of your own.
///
/// ```no_run
/// # use gpui_asterism::*;
/// let ini = CodeLanguage::new("ini", |code| {
///     let mut tokens = Vec::new();
///     let mut start = 0;
///     for line in code.split('\n') {
///         if line.starts_with(';') {
///             tokens.push((start..start + line.len(), CodeTokenKind::Comment));
///         } else if let Some(equals) = line.find('=') {
///             tokens.push((start..start + equals, CodeTokenKind::Property));
///         }
///         start += line.len() + 1;
///     }
///     tokens
/// })
/// .identifiers(["cfg"]);
///
/// CodeBlock::new("config", "; Colors\ntheme=dark").language(ini.clone());
/// Markdown::new("notes", "```ini\ntheme=dark\n```").code_languages([ini]);
/// ```
#[derive(Clone, Default)]
pub struct CodeLanguage {
    name: SharedString,
    identifiers: Vec<SharedString>,
    own: Option<Own>,
}

/// An app's own function, and its type, which tells it from another's.
#[derive(Clone)]
struct Own(Rc<dyn Fn(&str) -> Tokens>, TypeId);

impl CodeLanguage {
    /// A language called `name` whose code `tokenize` reads, by a parser of
    /// your own such as tree-sitter: the ranges, in bytes, that have a color
    /// of their own. What none covers keeps the text's color, and where two
    /// overlap the first to start wins.
    ///
    /// It gets the code as it is shown, with spaces for tabs and an empty
    /// line for each header of a diff. It is called when the code changes,
    /// not when something it captures does.
    pub fn new<F, T>(name: impl Into<SharedString>, tokenize: F) -> Self
    where
        F: Fn(&str) -> T + 'static,
        T: IntoIterator<Item = (Range<usize>, TokenKind)>,
    {
        let read = move |code: &str| within_lines(code, tokenize(code).into_iter().collect());
        Self {
            name: name.into(),
            identifiers: Vec::new(),
            own: Some(Own(Rc::new(read), TypeId::of::<F>())),
        }
    }

    /// The other words that name it after the fence of a
    /// [`Markdown`](crate::Markdown)'s code.
    #[must_use]
    pub fn identifiers<T: Into<SharedString>>(
        mut self,
        identifiers: impl IntoIterator<Item = T>,
    ) -> Self {
        self.identifiers = identifiers.into_iter().map(Into::into).collect();
        self
    }

    pub(crate) fn name(&self) -> &SharedString {
        &self.name
    }

    /// Whether `word` names it.
    pub(crate) fn answers_to(&self, word: &str) -> bool {
        self.name == word || self.identifiers.iter().any(|it| it == word)
    }

    /// The colored ranges of `code`, in order, each within a line.
    pub(crate) fn tokens(&self, code: &str) -> Tokens {
        match &self.own {
            Some(Own(read, _)) => read(code),
            None => tokenize(code, &self.name),
        }
    }
}

/// Languages are the same when they read code the same: a function written
/// where a view draws is another value each time, but of one type.
impl PartialEq for CodeLanguage {
    fn eq(&self, other: &Self) -> bool {
        let own = |language: &Self| language.own.as_ref().map(|Own(_, own)| *own);
        self.name == other.name && own(self) == own(other)
    }
}

impl std::fmt::Debug for CodeLanguage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CodeLanguage")
            .field("name", &self.name)
            .field("identifiers", &self.identifiers)
            .finish_non_exhaustive()
    }
}

impl From<SharedString> for CodeLanguage {
    fn from(name: SharedString) -> Self {
        Self {
            name,
            ..Self::default()
        }
    }
}

impl From<&'static str> for CodeLanguage {
    fn from(name: &'static str) -> Self {
        SharedString::from(name).into()
    }
}

impl From<String> for CodeLanguage {
    fn from(name: String) -> Self {
        SharedString::from(name).into()
    }
}

impl From<Arc<str>> for CodeLanguage {
    fn from(name: Arc<str>) -> Self {
        SharedString::from(name).into()
    }
}

/// `tokens` in order, without what overlaps an earlier one or is not in
/// `code`, and cut where its lines end.
fn within_lines(code: &str, mut tokens: Tokens) -> Tokens {
    tokens.sort_by_key(|(range, _)| range.start);
    let mut out = Vec::with_capacity(tokens.len());
    let mut end = 0;
    for (range, kind) in tokens {
        let start = range.start.max(end);
        let Some(text) = code.get(start..range.end.min(code.len())) else {
            continue;
        };
        let mut at = start;
        for line in text.split('\n') {
            if !line.is_empty() {
                out.push((at..at + line.len(), kind));
            }
            at += line.len() + 1;
        }
        end = start + text.len();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{TokenKind::*, *};

    #[test]
    fn an_apps_tokens_are_put_in_order_and_in_lines() {
        let own = |tokens: Tokens| CodeLanguage::new("own", move |_| tokens.clone());
        let code = "one two\nthree é";
        assert_eq!(
            own(vec![(4..13, Comment), (0..3, Keyword)]).tokens(code),
            [(0..3, Keyword), (4..7, Comment), (8..13, Comment)]
        );
        assert_eq!(
            own(vec![(0..5, Type), (2..7, Number), (1..4, Tag)]).tokens(code),
            [(0..5, Type), (5..7, Number)]
        );
        // Past the end, inside a character, and the wrong way around.
        assert_eq!(own(vec![(8..99, Type)]).tokens(code), [(8..16, Type)]);
        assert!(
            own(vec![(14..15, Type), (40..50, Type)])
                .tokens(code)
                .is_empty()
        );
    }

    #[test]
    fn a_function_written_in_place_is_the_same_language() {
        let zig = |name: &'static str| CodeLanguage::new(name, |_| [(0..1, Keyword)]);
        assert_eq!(zig("zig"), zig("zig"));
        assert_ne!(zig("zig"), zig("zag"));
        assert_ne!(zig("zig"), "zig".into());
        assert_ne!(zig("zig"), CodeLanguage::new("zig", |_| [(0..1, Type)]));
    }

    #[test]
    fn a_name_picks_a_bundled_grammar() {
        let json = CodeLanguage::from("json");
        assert_eq!(json.tokens("true"), [(0..4, Constant)]);
        assert!(json.answers_to("json") && !json.answers_to("js"));
        let own = CodeLanguage::new("Zig", |_| Tokens::new()).identifiers(["zig", "z"]);
        assert!(own.answers_to("Zig") && own.answers_to("z"));
    }
}
