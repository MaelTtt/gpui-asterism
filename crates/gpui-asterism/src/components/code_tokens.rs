//! Astryx's code tokenizer (`CodeBlock/tokenizer.ts`): the ranges of a code
//! string its syntax colors apply to.

use std::{ops::Range, sync::LazyLock};

use asterism_tokens::{Color, Tokens};
use regex::Regex;

/// What a token is, which picks its `--color-syntax-*` color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TokenKind {
    Comment,
    Constant,
    Function,
    Keyword,
    Number,
    Operator,
    Property,
    Punctuation,
    String,
    Type,
}

impl TokenKind {
    pub(crate) fn color(self, t: &Tokens) -> Color {
        match self {
            Self::Comment => t.color.syntax_comment,
            Self::Constant => t.color.syntax_constant,
            Self::Function => t.color.syntax_function,
            Self::Keyword => t.color.syntax_keyword,
            Self::Number => t.color.syntax_number,
            Self::Operator => t.color.syntax_operator,
            Self::Property => t.color.syntax_property,
            Self::Punctuation => t.color.syntax_punctuation,
            Self::String => t.color.syntax_string,
            Self::Type => t.color.syntax_type,
        }
    }
}

/// A language's rules, tried in order at each position. A rule's one capture
/// group is its token; what follows the group stands in for a lookahead,
/// which `regex` does not have. `\b` reads ASCII words, as in JavaScript.
type Rules = &'static [(TokenKind, &'static str)];

/// Astryx leaves JSON's punctuation in the text's own color.
const JSON: Rules = &[
    (
        TokenKind::Property,
        r#"("(?:[^"\\]|\\.)*")[ \t\r\n\x0B\x0C]*:"#,
    ),
    (TokenKind::String, r#"("(?:[^"\\]|\\.)*")"#),
    (
        TokenKind::Number,
        r"(-?\b[0-9]+\.?[0-9]*(?:[eE][+-]?[0-9]+)?\b)",
    ),
    (TokenKind::Constant, r"(\b(?:true|false|null)\b)"),
];

const RUST: Rules = &[
    (TokenKind::Comment, r"(/\*(?s:.*?)\*/)"),
    (TokenKind::Comment, r"(//[^\n]*)"),
    (TokenKind::Constant, r"(#!?\[[^\]\n]*\])"),
    (
        TokenKind::Function,
        r"(\b[a-zA-Z_][0-9A-Za-z_]*!)[ \t\r\n\x0B\x0C]*[(\[{]",
    ),
    // Astryx closes a raw string on as many `#` as opened it; `regex` has no
    // backreference, so each count is spelled out.
    (
        TokenKind::String,
        r#####"(\bb?r"(?s:.*?)"|\bb?r#"(?s:.*?)"#|\bb?r##"(?s:.*?)"##|\bb?r###"(?s:.*?)"###|\bb?r####"(?s:.*?)"####)"#####,
    ),
    // A lifetime, not a character: no quote closes it.
    (
        TokenKind::Type,
        r"('[a-z_][0-9A-Za-z_]*)(?:[^0-9A-Za-z_']|\z)",
    ),
    (TokenKind::String, r#"("(?:[^"\\\n]|\\.)*")"#),
    (TokenKind::String, r"('(?:[^'\\\n]|\\.)*')"),
    (
        TokenKind::Number,
        r"(\b(?:0[xX][0-9a-fA-F_]+|0[bB][01_]+|0[oO][0-7_]+|[0-9][0-9_]*\.?[0-9_]*(?:[eE][+-]?[0-9]+)?)[a-zA-Z]*\b)",
    ),
    (
        TokenKind::Keyword,
        r"(\b(?:as|async|await|break|const|continue|crate|dyn|else|enum|extern|false|fn|for|if|impl|in|let|loop|match|mod|move|mut|pub|ref|return|self|Self|static|struct|super|trait|true|type|unsafe|use|where|while)\b)",
    ),
    (
        TokenKind::Function,
        r"(\b[a-zA-Z_$][0-9A-Za-z_$]*)[ \t\r\n\x0B\x0C]*\(",
    ),
    (TokenKind::Type, r"(\b[A-Z][a-zA-Z0-9_]*\b)"),
    (TokenKind::Operator, r"([+\-*/%=!<>&|^~?:]+)"),
    (TokenKind::Punctuation, r"([{}()\[\];,.@])"),
];

struct Grammar {
    regex: Regex,
    rules: Rules,
}

impl Grammar {
    fn new(rules: Rules) -> Self {
        let pattern = rules
            .iter()
            .map(|(_, rule)| rule.replace(r"\b", r"(?-u:\b)"))
            .collect::<Vec<_>>()
            .join("|");
        Self {
            regex: Regex::new(&pattern).expect("the grammars are constants a test compiles"),
            rules,
        }
    }

    fn of(language: &str) -> Option<&'static Self> {
        static JSON_GRAMMAR: LazyLock<Grammar> = LazyLock::new(|| Grammar::new(JSON));
        static RUST_GRAMMAR: LazyLock<Grammar> = LazyLock::new(|| Grammar::new(RUST));
        match language {
            "json" => Some(&JSON_GRAMMAR),
            "rust" | "rs" => Some(&RUST_GRAMMAR),
            _ => None,
        }
    }
}

/// The tokens of `code`, in order and without overlap, each within one line;
/// none for a language without a grammar.
pub(crate) fn tokenize(code: &str, language: &str) -> Vec<(Range<usize>, TokenKind)> {
    let mut tokens = Vec::new();
    let Some(grammar) = Grammar::of(language) else {
        return tokens;
    };
    let mut position = 0;
    while let Some(found) = grammar.regex.captures_at(code, position) {
        let Some((token, kind)) = grammar
            .rules
            .iter()
            .enumerate()
            .find_map(|(i, (kind, _))| Some((found.get(i + 1)?.range(), *kind)))
        else {
            break;
        };
        // Astryx reads each line on its own: a token that runs past its line
        // is cut there, and the next line starts afresh.
        let line_end = code[token.start..]
            .find('\n')
            .map_or(code.len(), |length| token.start + length);
        position = if token.end > line_end {
            line_end + 1
        } else {
            token.end
        };
        tokens.push((token.start..token.end.min(line_end), kind));
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read<'a>(code: &'a str, language: &str) -> Vec<(&'a str, TokenKind)> {
        tokenize(code, language)
            .into_iter()
            .map(|(range, kind)| (&code[range], kind))
            .collect()
    }

    #[test]
    fn json_tells_names_from_strings() {
        use TokenKind::*;
        assert_eq!(
            read(r#"{"a\"b" : ["x", -1.5e3, true, null]}"#, "json"),
            [
                (r#""a\"b""#, Property),
                (r#""x""#, String),
                ("-1.5e3", Number),
                ("true", Constant),
                ("null", Constant),
            ]
        );
    }

    #[test]
    fn rust_tells_lifetimes_from_characters_and_macros_from_calls() {
        use TokenKind::*;
        assert_eq!(
            read("fn f<'a>(c: &'a str) { p!('a', r#\"\"q\"\"#) }", "rust"),
            [
                ("fn", Keyword),
                ("<", Operator),
                ("'a", Type),
                (">", Operator),
                ("(", Punctuation),
                (":", Operator),
                ("&", Operator),
                ("'a", Type),
                (")", Punctuation),
                ("{", Punctuation),
                ("p!", Function),
                ("(", Punctuation),
                ("'a'", String),
                (",", Punctuation),
                ("r#\"\"q\"\"#", String),
                (")", Punctuation),
                ("}", Punctuation),
            ]
        );
    }

    #[test]
    fn a_token_past_its_line_is_cut_and_the_next_line_starts_afresh() {
        use TokenKind::*;
        assert_eq!(
            read("/* é\nlet */", "rs"),
            [("/* é", Comment), ("let", Keyword), ("*/", Operator)]
        );
    }

    #[test]
    fn a_raw_string_ends_at_as_many_hashes_as_it_started_with() {
        for hashes in ["", "#", "##", "###", "####"] {
            let fewer = hashes.strip_suffix('#').map_or("", |_| "\"# ");
            let inside = if hashes.len() > 1 { fewer } else { "" };
            let string = format!("r{hashes}\"a {inside}b\"{hashes}");
            assert_eq!(
                read(&format!("{string};"), "rust")[0],
                (string.as_str(), TokenKind::String),
            );
        }
    }

    #[test]
    fn other_languages_have_no_tokens() {
        assert!(tokenize("let a = 1;", "plaintext").is_empty());
    }
}
