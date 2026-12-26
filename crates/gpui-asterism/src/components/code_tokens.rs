//! Astryx's code tokenizer (`CodeBlock/tokenizer.ts`, `CodeBlock/grammar.ts`):
//! the ranges of a code string its syntax colors apply to.

use std::{ops::Range, sync::LazyLock};

use asterism_tokens::{Color, Tokens};
use regex::Regex;

/// What a piece of code is, which picks its color among the theme's syntax
/// colors (`--color-syntax-*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TokenKind {
    Attribute,
    Comment,
    Constant,
    Function,
    Keyword,
    Number,
    Operator,
    Property,
    Punctuation,
    String,
    Tag,
    Type,
}

use TokenKind::*;

impl TokenKind {
    pub(crate) fn color(self, t: &Tokens) -> Color {
        match self {
            Attribute => t.color.syntax_attribute,
            Comment => t.color.syntax_comment,
            Constant => t.color.syntax_constant,
            Function => t.color.syntax_function,
            Keyword => t.color.syntax_keyword,
            Number => t.color.syntax_number,
            Operator => t.color.syntax_operator,
            Property => t.color.syntax_property,
            Punctuation => t.color.syntax_punctuation,
            Self::String => t.color.syntax_string,
            Tag => t.color.syntax_tag,
            Type => t.color.syntax_type,
        }
    }
}

/// What a rule's match becomes.
#[derive(Clone, Copy)]
enum Paint {
    As(TokenKind),
    /// Read whole, so that no other rule matches inside it, and left in the
    /// text's own color.
    Plain,
    /// A property after `->` or `::`, and plain elsewhere.
    Member,
}

/// A language's rule: what a match is, its pattern, and the pattern that has
/// to follow it (`regex` has no lookahead).
struct Rule(Paint, &'static str, &'static str);

fn rule(kind: TokenKind, pattern: &'static str) -> Rule {
    Rule(Paint::As(kind), pattern, "")
}

fn rule_before(kind: TokenKind, pattern: &'static str, follows: &'static str) -> Rule {
    Rule(Paint::As(kind), pattern, follows)
}

fn plain(pattern: &'static str) -> Rule {
    Rule(Paint::Plain, pattern, "")
}

const BLOCK_COMMENT: &str = r"/\*(?s:.*?)\*/";
const LINE_COMMENT: &str = r"//[^\n]*";
const HASH_COMMENT: &str = r"#[^\n]*";
const DOUBLE_QUOTED: &str = r#""(?:[^"\\]|\\.)*""#;
const SINGLE_QUOTED: &str = r"'(?:[^'\\]|\\.)*'";
const DOUBLE_QUOTED_LINE: &str = r#""(?:[^"\\\n]|\\.)*""#;
const SINGLE_QUOTED_LINE: &str = r"'(?:[^'\\\n]|\\.)*'";
const HEX: &str = r"\b0[xX][0-9a-fA-F_]+\b";
const BINARY: &str = r"\b0[bB][01_]+\b";
const OCTAL: &str = r"\b0[oO][0-7_]+\b";
const NUMBER: &str = r"\b(?:0[xX][\da-fA-F_]+|0[bB][01_]+|0[oO][0-7_]+|\d[\d_]*\.?[\d_]*(?:[eE][+-]?\d+)?)[a-zA-Z]*\b";
const NAME: &str = r"\b[a-zA-Z_]\w*";
const DOLLAR_NAME: &str = r"\b[a-zA-Z_$][\w$]*";
const CALL: &str = r"\s*\(";
const TYPE_NAME: &str = r"\b[A-Z][a-zA-Z0-9_]*\b";
const PUNCTUATION: &str = r"[{}()\[\];,.@]";
/// A preprocessor directive at the start of a line (`#include`).
const DIRECTIVE: &str = r"(?m:^)[ \t]*#\s*\w+";

fn script() -> Vec<Rule> {
    vec![
        rule(Comment, BLOCK_COMMENT),
        rule(Comment, LINE_COMMENT),
        rule(TokenKind::String, r"`(?:[^`\\]|\\.)*`"),
        rule(TokenKind::String, DOUBLE_QUOTED),
        rule(TokenKind::String, SINGLE_QUOTED),
        rule(Constant, r"@\w+"),
        rule(Number, HEX),
        rule(Number, BINARY),
        rule(Number, OCTAL),
        rule(Number, r"\b\d[\d_]*\.?[\d_]*(?:[eE][+-]?\d+)?\b"),
        rule(
            Keyword,
            r"\b(?:const|let|var|function|class|if|else|for|while|return|import|export|from|default|async|await|try|catch|throw|new|typeof|instanceof|interface|type|enum|extends|implements|switch|case|break|continue|do|in|of|void|null|undefined|true|false|this|super|yield|delete|static|public|private|protected|readonly|abstract|as|is|keyof|declare|module|namespace|require)\b",
        ),
        rule_before(Function, DOLLAR_NAME, CALL),
        rule(Type, TYPE_NAME),
        rule(Operator, r"[+\-*/%=!<>&|^~?:]+"),
        rule(Punctuation, r"[{}()\[\];,.]"),
        plain(r"\b[a-zA-Z_$][\w$]*\b"),
    ]
}

/// Astryx leaves JSON's punctuation in the text's own color.
fn json() -> Vec<Rule> {
    vec![
        rule_before(Property, DOUBLE_QUOTED, r"\s*:"),
        rule(TokenKind::String, DOUBLE_QUOTED),
        rule(Number, r"-?\b\d+\.?\d*(?:[eE][+-]?\d+)?\b"),
        rule(Constant, r"\b(?:true|false|null)\b"),
    ]
}

fn markup() -> Vec<Rule> {
    vec![
        rule(Comment, r"<!--(?s:.*?)-->"),
        rule(Keyword, r"<!(?i-u:DOCTYPE)[^>]*>"),
        rule(Tag, r"</[a-zA-Z][\w-]*\s*>"),
        rule(Tag, r"<[a-zA-Z][\w-]*"),
        rule(Tag, r"/?>"),
        rule(TokenKind::String, DOUBLE_QUOTED),
        rule(TokenKind::String, SINGLE_QUOTED),
        rule_before(Attribute, r"\b[a-zA-Z_:][\w:.-]*", r"\s*="),
        rule(Operator, r"="),
    ]
}

fn css() -> Vec<Rule> {
    vec![
        rule(Comment, BLOCK_COMMENT),
        rule(Comment, LINE_COMMENT),
        rule(TokenKind::String, DOUBLE_QUOTED),
        rule(TokenKind::String, SINGLE_QUOTED),
        plain(r"--[a-zA-Z_-][\w-]*"),
        rule(
            Number,
            r"-?\b\d+\.?\d*(?:px|em|rem|%|vh|vw|vmin|vmax|ch|ex|deg|rad|turn|s|ms|fr)?\b",
        ),
        rule(Constant, r"#[0-9a-fA-F]{3,8}\b"),
        rule(
            Keyword,
            r"\b(?:important|inherit|initial|unset|revert|auto|none)\b",
        ),
        rule(Keyword, r"@[a-zA-Z][\w-]*"),
        rule(Tag, r"[.#][a-zA-Z_-][\w-]*"),
        rule(Keyword, r"::?[a-zA-Z][\w-]*"),
        rule_before(Function, r"\b[a-zA-Z_-][\w-]*", CALL),
        rule_before(Property, r"[a-zA-Z_-][\w-]*", r"\s*:"),
        rule(Punctuation, r"[{}()\[\];:,]"),
        rule(Operator, r"[+~>*=|^$]"),
    ]
}

fn python() -> Vec<Rule> {
    vec![
        rule(TokenKind::String, r#""""(?s:.*?)""""#),
        rule(TokenKind::String, r"'''(?s:.*?)'''"),
        rule(TokenKind::String, r#"f"(?:[^"\\]|\\.)*""#),
        rule(TokenKind::String, r"f'(?:[^'\\]|\\.)*'"),
        rule(Comment, HASH_COMMENT),
        rule(TokenKind::String, DOUBLE_QUOTED),
        rule(TokenKind::String, SINGLE_QUOTED),
        rule(Constant, r"@[\w.]+"),
        rule(Number, HEX),
        rule(Number, BINARY),
        rule(Number, OCTAL),
        rule(Number, r"\b\d[\d_]*\.?[\d_]*(?:[eE][+-]?\d+)?j?\b"),
        rule(
            Keyword,
            r"\b(?:def|class|if|elif|else|for|while|return|import|from|as|with|try|except|raise|True|False|None|and|or|not|in|is|lambda|yield|async|await|pass|break|continue|del|global|nonlocal|assert|finally|print|self|cls)\b",
        ),
        rule_before(Function, NAME, CALL),
        rule(Type, TYPE_NAME),
        rule(Operator, r"[+\-*/%=!<>&|^~@:]+"),
        rule(Punctuation, r"[{}()\[\];,.]"),
        plain(r"\b[a-zA-Z_]\w*\b"),
    ]
}

fn shell() -> Vec<Rule> {
    vec![
        rule(Comment, HASH_COMMENT),
        rule(TokenKind::String, DOUBLE_QUOTED),
        rule(TokenKind::String, r"'[^']*'"),
        plain(r"\$\{[^}]+\}"),
        plain(r"\$[a-zA-Z_]\w*"),
        plain(r"\$[0-9@#?*!$-]"),
        rule(Number, r"\b\d+\b"),
        rule(
            Keyword,
            r"\b(?:if|then|else|elif|fi|for|do|done|while|until|case|esac|function|in|select|return|exit|local|export|source|alias|unalias|readonly|shift|eval|exec|set|unset|trap|wait|read|echo|printf|test|true|false)\b",
        ),
        rule_before(Function, NAME, CALL),
        rule(Operator, r"[|&<>;!]+"),
        rule(Punctuation, r"[{}()\[\]]"),
    ]
}

fn php() -> Vec<Rule> {
    vec![
        rule(Comment, BLOCK_COMMENT),
        rule(Comment, LINE_COMMENT),
        rule(Comment, HASH_COMMENT),
        rule(TokenKind::String, DOUBLE_QUOTED),
        rule(TokenKind::String, SINGLE_QUOTED),
        plain(r"\$[a-zA-Z_]\w*"),
        rule(Number, r"\b0[xX][0-9a-fA-F]+\b"),
        rule(Number, r"\b\d+\.?\d*(?:[eE][+-]?\d+)?\b"),
        rule(
            Keyword,
            r"\b(?:function|class|if|else|elseif|for|foreach|while|return|echo|public|private|protected|static|new|try|catch|throw|namespace|use|require|require_once|include|include_once|extends|implements|interface|abstract|final|const|var|true|false|null|array|isset|unset|empty|list|match|enum|switch|case|break|continue|do|yield|fn)\b",
        ),
        rule_before(Function, NAME, CALL),
        rule(Type, TYPE_NAME),
        rule(Operator, r"[+\-*/%=!<>&|^~?:.]+"),
        rule(Constant, r"@\w+"),
        rule(Punctuation, r"[{}()\[\];,.]"),
    ]
}

fn hack() -> Vec<Rule> {
    vec![
        rule(Comment, BLOCK_COMMENT),
        rule(Comment, LINE_COMMENT),
        rule(TokenKind::String, DOUBLE_QUOTED),
        rule(TokenKind::String, SINGLE_QUOTED),
        plain(r"\$[a-zA-Z_]\w*"),
        rule(Number, r"\b0[xX][0-9a-fA-F]+\b"),
        rule(Number, r"\b\d+\.?\d*(?:[eE][+-]?\d+)?\b"),
        rule(
            Keyword,
            r"\b(?:function|class|if|else|for|foreach|while|return|echo|public|private|protected|static|new|try|catch|throw|namespace|use|require|include|extends|implements|interface|abstract|final|const|shape|vec|dict|keyset|async|await|concurrent|enum|type|newtype|tuple|inout)\b",
        ),
        rule(Type, TYPE_NAME),
        rule_before(Function, NAME, CALL),
        Rule(Paint::Member, r"\b[a-zA-Z_]\w*\b", ""),
        rule(Operator, r"[+\-*/%=!<>&|^~?:.]+"),
        rule(Constant, r"<<\w+"),
        rule(Punctuation, r"[{}()\[\];,.]"),
    ]
}

fn yaml() -> Vec<Rule> {
    vec![
        rule(Comment, HASH_COMMENT),
        rule(TokenKind::String, DOUBLE_QUOTED),
        rule(TokenKind::String, SINGLE_QUOTED),
        rule(Constant, r"\b(?i-u:true|false|yes|no|on|off|null|~)\b"),
        plain(r"[&*]\w+"),
        rule(Type, r"!!\w+"),
        rule(Number, r"\b-?\d+\.?\d*(?:[eE][+-]?\d+)?\b"),
        rule_before(Property, r"(?m:^)[ \t]*\w[\w ./-]*", r"\s*:"),
        rule(Keyword, r"---"),
        rule(Keyword, r"\.\.\."),
        rule(Operator, r"[:|>\-?]"),
        rule(Punctuation, r"[{}()\[\],]"),
        plain(r"\b[a-zA-Z_]\w*\b"),
    ]
}

fn markdown() -> Vec<Rule> {
    vec![
        rule(Keyword, r"(?m:^)```\w*(?m:$)"),
        rule(Keyword, r"(?m:^)#{1,6}\s+.*"),
        rule(Keyword, r"(?m:^)---(?m:$)"),
        rule(Keyword, r"(?m:^)\*\*\*(?m:$)"),
        rule(TokenKind::String, r"\*\*(?:[^*]|\*[^*])+\*\*"),
        rule(TokenKind::String, r"\*[^*]+\*"),
        rule(Constant, r"`[^`]+`"),
        rule(Function, r"\[[^\]]+\]\([^)]+\)"),
        rule(Comment, r"(?m:^)>\s+.*"),
        rule(Operator, r"(?m:^)\s*[-*+]\s"),
        rule(Number, r"(?m:^)\s*\d+\.\s"),
    ]
}

fn sql() -> Vec<Rule> {
    vec![
        rule(Comment, r"--[^\n]*"),
        rule(Comment, BLOCK_COMMENT),
        rule(TokenKind::String, r"'(?:[^']|'')*'"),
        rule(Property, r#""[^"\n]*"|`[^`\n]*`"#),
        rule(Number, NUMBER),
        rule(
            Keyword,
            r"\b(?i-u:select|from|where|and|or|not|in|is|null|as|join|inner|left|right|full|outer|cross|on|group|by|order|having|limit|offset|union|all|distinct|insert|into|values|update|set|delete|create|table|view|index|drop|alter|add|primary|key|foreign|references|with|case|when|then|else|end|exists|between|like|asc|desc|true|false|default|returning|interval)\b",
        ),
        rule_before(Function, DOLLAR_NAME, CALL),
        rule(Operator, r"[+\-*/%=<>!|]+"),
        rule(Punctuation, PUNCTUATION),
    ]
}

fn c_like(keywords: &'static str, extra: impl IntoIterator<Item = Rule>) -> Vec<Rule> {
    c_like_with(&[BLOCK_COMMENT, LINE_COMMENT], keywords, extra)
}

/// Astryx's `cLike`: comments, the language's `extra` rules, strings,
/// numbers, keywords, calls, type names, operators and punctuation.
fn c_like_with(
    comments: &[&'static str],
    keywords: &'static str,
    extra: impl IntoIterator<Item = Rule>,
) -> Vec<Rule> {
    let mut rules: Vec<_> = comments.iter().map(|&c| rule(Comment, c)).collect();
    rules.extend(extra);
    rules.extend([
        rule(TokenKind::String, DOUBLE_QUOTED_LINE),
        rule(TokenKind::String, SINGLE_QUOTED_LINE),
        rule(Number, NUMBER),
        rule(Keyword, keywords),
        rule_before(Function, DOLLAR_NAME, CALL),
        rule(Type, TYPE_NAME),
        rule(Operator, r"[+\-*/%=!<>&|^~?:]+"),
        rule(Punctuation, PUNCTUATION),
    ]);
    rules
}

fn c() -> Vec<Rule> {
    c_like(
        r"\b(?:auto|break|case|char|const|continue|default|do|double|else|enum|extern|float|for|goto|if|inline|int|long|register|restrict|return|short|signed|sizeof|static|struct|switch|typedef|union|unsigned|void|volatile|while|bool|true|false|NULL|nullptr)\b",
        [rule(Keyword, DIRECTIVE)],
    )
}

fn cpp() -> Vec<Rule> {
    c_like(
        r"\b(?:auto|break|case|char|const|continue|default|do|double|else|enum|extern|float|for|goto|if|inline|int|long|register|restrict|return|short|signed|sizeof|static|struct|switch|typedef|union|unsigned|void|volatile|while|bool|true|false|NULL|nullptr|alignas|alignof|catch|class|concept|constexpr|consteval|co_await|co_return|co_yield|decltype|delete|explicit|export|friend|mutable|namespace|new|noexcept|operator|override|private|protected|public|requires|static_assert|template|this|throw|try|typename|using|virtual|final)\b",
        [
            rule(Keyword, DIRECTIVE),
            // Astryx closes it on the delimiter that opened it; without a
            // backreference, only the empty one is read.
            rule(TokenKind::String, r#"\b(?:u8|[uUL])?R"\((?s:.*?)\)""#),
        ],
    )
}

fn rust() -> Vec<Rule> {
    c_like(
        r"\b(?:as|async|await|break|const|continue|crate|dyn|else|enum|extern|false|fn|for|if|impl|in|let|loop|match|mod|move|mut|pub|ref|return|self|Self|static|struct|super|trait|true|type|unsafe|use|where|while)\b",
        [
            rule(Constant, r"#!?\[[^\]\n]*\]"),
            rule_before(Function, r"\b[a-zA-Z_]\w*!", r"\s*[(\[{]"),
            // Astryx closes a raw string on as many `#` as opened it; `regex`
            // has no backreference, so each count is spelled out.
            rule(
                TokenKind::String,
                r#####"\bb?r"(?s:.*?)"|\bb?r#"(?s:.*?)"#|\bb?r##"(?s:.*?)"##|\bb?r###"(?s:.*?)"###|\bb?r####"(?s:.*?)"####"#####,
            ),
            // A lifetime, not a character: no quote closes it.
            rule_before(Type, r"'[a-z_]\w*", r"(?:[^\w']|\z)"),
        ],
    )
}

fn kotlin() -> Vec<Rule> {
    c_like(
        r"\b(?:as|break|class|continue|do|else|false|for|fun|if|in|interface|is|null|object|package|return|super|this|throw|true|try|typealias|val|var|when|while|by|constructor|init|companion|data|sealed|enum|open|override|private|protected|public|internal|suspend|inline|lateinit|import)\b",
        [
            rule(Constant, r"@\w+"),
            rule(TokenKind::String, r#""""(?s:.*?)""""#),
        ],
    )
}

fn swift() -> Vec<Rule> {
    c_like(
        r"\b(?:associatedtype|class|deinit|enum|extension|func|import|init|inout|internal|let|open|operator|private|protocol|public|static|struct|subscript|typealias|var|break|case|continue|default|defer|do|else|fallthrough|for|guard|if|in|repeat|return|switch|where|while|as|catch|false|is|nil|rethrows|super|self|Self|throw|throws|true|try|async|await|actor|some|any)\b",
        [
            // As Rust's raw strings.
            rule(
                TokenKind::String,
                r####"###"(?s:.*?)"###|##"(?s:.*?)"##|#"(?s:.*?)"#"####,
            ),
            rule(Constant, r"[@#]\w+"),
            rule(TokenKind::String, r#""""(?s:.*?)""""#),
        ],
    )
}

fn go() -> Vec<Rule> {
    c_like(
        r"\b(?:break|case|chan|const|continue|default|defer|else|fallthrough|for|func|go|goto|if|import|interface|map|package|range|return|select|struct|switch|type|var|true|false|nil|iota)\b",
        [rule(TokenKind::String, r"`[^`]*`")],
    )
}

fn dockerfile() -> Vec<Rule> {
    vec![
        rule(Comment, HASH_COMMENT),
        rule(
            Keyword,
            r"(?m:^)[ \t]*(?i-u:FROM|RUN|CMD|LABEL|EXPOSE|ENV|ADD|COPY|ENTRYPOINT|VOLUME|USER|WORKDIR|ARG|ONBUILD|STOPSIGNAL|HEALTHCHECK|SHELL)\b",
        ),
        rule(Keyword, r"\bAS\b"),
        rule(TokenKind::String, DOUBLE_QUOTED_LINE),
        rule(TokenKind::String, SINGLE_QUOTED_LINE),
        plain(r"\$\{?\w+\}?"),
        rule(Number, NUMBER),
        rule(Operator, r"[&|\\=]+"),
    ]
}

fn graphql() -> Vec<Rule> {
    c_like_with(
        &[HASH_COMMENT],
        r"\b(?:query|mutation|subscription|fragment|on|type|input|enum|interface|union|scalar|schema|extend|directive|implements|repeatable|true|false|null)\b",
        [
            plain(r"\$\w+"),
            rule(Constant, r"@\w+"),
            rule(TokenKind::String, r#""""(?s:.*?)""""#),
        ],
    )
}

fn java() -> Vec<Rule> {
    c_like(
        r"\b(?:abstract|assert|boolean|break|byte|case|catch|char|class|const|continue|default|do|double|else|enum|extends|final|finally|float|for|if|implements|import|instanceof|int|interface|long|native|new|package|private|protected|public|return|short|static|super|switch|synchronized|this|throw|throws|transient|try|var|void|volatile|while|record|sealed|permits|yield|true|false|null)\b",
        [
            rule(Constant, r"@\w+"),
            rule(TokenKind::String, r#""""(?s:.*?)""""#),
        ],
    )
}

fn lua() -> Vec<Rule> {
    c_like_with(
        // Astryx closes a long bracket on as many `=` as opened it, as Rust's
        // raw strings above.
        &[
            r"--\[\[(?s:.*?)\]\]|--\[=\[(?s:.*?)\]=\]|--\[==\[(?s:.*?)\]==\]|--\[===\[(?s:.*?)\]===\]",
            r"--[^\n]*",
        ],
        r"\b(?:and|break|do|else|elseif|end|false|for|function|goto|if|in|local|nil|not|or|repeat|return|then|true|until|while)\b",
        [rule(
            TokenKind::String,
            r"\[\[(?s:.*?)\]\]|\[=\[(?s:.*?)\]=\]|\[==\[(?s:.*?)\]==\]|\[===\[(?s:.*?)\]===\]",
        )],
    )
}

fn objective_c() -> Vec<Rule> {
    c_like(
        r"\b(?:auto|break|case|char|const|continue|default|do|double|else|enum|extern|float|for|goto|if|inline|int|long|register|restrict|return|short|signed|sizeof|static|struct|switch|typedef|union|unsigned|void|volatile|while|bool|true|false|NULL|nullptr|alignas|alignof|catch|class|concept|constexpr|consteval|co_await|co_return|co_yield|decltype|delete|explicit|export|friend|mutable|namespace|new|noexcept|operator|override|private|protected|public|requires|static_assert|template|this|throw|try|typename|using|virtual|final|id|self|super|nil|Nil|YES|NO|SEL|BOOL|instancetype)\b",
        [
            rule(Keyword, DIRECTIVE),
            rule(TokenKind::String, r#"@"(?:[^"\\\n]|\\.)*""#),
            rule(Keyword, r"@\w+"),
        ],
    )
}

fn powershell() -> Vec<Rule> {
    c_like_with(
        &[HASH_COMMENT],
        r"\b(?:begin|break|catch|class|continue|data|do|dynamicparam|else|elseif|end|exit|filter|finally|for|foreach|function|if|in|param|process|return|switch|throw|trap|try|until|using|while)\b",
        [
            rule(Comment, r"<#(?s:.*?)#>"),
            plain(r"\$[\w:]+"),
            rule(Function, r"\b[A-Z][a-z]+-[A-Z]\w*"),
            rule(Operator, r"-[a-z]+\b"),
        ],
    )
}

fn ruby() -> Vec<Rule> {
    c_like_with(
        &[HASH_COMMENT],
        r"\b(?:alias|and|begin|break|case|class|def|defined|do|else|elsif|end|ensure|false|for|if|in|module|next|nil|not|or|redo|rescue|retry|return|self|super|then|true|undef|unless|until|when|while|yield|require|attr_accessor)\b",
        [rule(Constant, r":\w+"), plain(r"@{1,2}\w+|\$\w+")],
    )
}

fn thrift() -> Vec<Rule> {
    c_like_with(
        &[BLOCK_COMMENT, LINE_COMMENT, HASH_COMMENT],
        r"\b(?:namespace|include|cpp_include|typedef|enum|struct|union|exception|service|extends|oneway|void|throws|const|required|optional|bool|byte|i8|i16|i32|i64|double|string|binary|list|set|map|true|false)\b",
        [],
    )
}

fn toml() -> Vec<Rule> {
    vec![
        rule(Comment, HASH_COMMENT),
        rule(Tag, r"(?m:^)[ \t]*\[\[?[^\]\n]+\]\]?"),
        rule_before(Property, r#"(?m:^)[ \t]*[\w."'-]+"#, r"\s*="),
        rule(TokenKind::String, r#""""(?s:.*?)"""|'''(?s:.*?)'''"#),
        rule(TokenKind::String, DOUBLE_QUOTED_LINE),
        rule(TokenKind::String, r"'[^'\n]*'"),
        rule(Constant, r"\b(?:true|false)\b"),
        rule(Number, r"[+-]?\b\d[\d_:.TZ+-]*\b"),
        rule(Operator, r"="),
        rule(Punctuation, r"[\[\]{},.]"),
    ]
}

/// The grammar each language name reads with, compiled when first used.
macro_rules! languages {
    ($($($name:literal)|+ => $rules:expr,)+) => {
        fn grammar(language: &str) -> Option<&'static Grammar> {
            match language {
                $($($name)|+ => {
                    static GRAMMAR: LazyLock<Grammar> = LazyLock::new(|| Grammar::new($rules()));
                    Some(&GRAMMAR)
                })+
                _ => None,
            }
        }

        #[cfg(test)]
        const LANGUAGES: &[&str] = &[$($($name),+),+];
    };
}

languages! {
    "typescript" | "javascript" | "tsx" | "jsx" | "ts" | "js" => script,
    "json" => json,
    "html" | "xml" | "svg" => markup,
    "css" | "scss" | "less" => css,
    "python" | "py" => python,
    "bash" | "sh" | "zsh" | "shell" => shell,
    "php" => php,
    "hack" => hack,
    "yaml" | "yml" => yaml,
    "markdown" | "md" => markdown,
    "c" | "h" => c,
    "cpp" | "c++" | "cc" | "cxx" | "hpp" | "hh" => cpp,
    "sql" => sql,
    "rust" | "rs" => rust,
    "kotlin" | "kt" | "kts" => kotlin,
    "swift" => swift,
    "go" | "golang" => go,
    "dockerfile" | "docker" => dockerfile,
    "graphql" | "gql" => graphql,
    "java" => java,
    "lua" => lua,
    "objective-c" | "objc" | "m" | "mm" => objective_c,
    "powershell" | "ps1" | "pwsh" => powershell,
    "ruby" | "rb" => ruby,
    "thrift" => thrift,
    "toml" => toml,
}

/// A language's rules as one pattern, which tries them in order at each
/// position; the group that matched tells the rule.
struct Grammar {
    regex: Regex,
    paints: Vec<Paint>,
}

impl Grammar {
    fn new(rules: Vec<Rule>) -> Self {
        let pattern = rules
            .iter()
            .map(|Rule(_, token, follows)| format!("({}){}", ascii(token), ascii(follows)))
            .collect::<Vec<_>>()
            .join("|");
        Self {
            regex: Regex::new(&pattern).expect("the grammars are constants a test compiles"),
            paints: rules.into_iter().map(|Rule(paint, ..)| paint).collect(),
        }
    }
}

/// `pattern` with `\w`, `\d`, `\s` and `\b` reading ASCII, as JavaScript's do
/// (its `\s` also reads a few other spaces, which code does not use).
fn ascii(pattern: &str) -> std::string::String {
    let mut out = std::string::String::with_capacity(pattern.len());
    let mut in_class = false;
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            match c {
                '[' => in_class = true,
                ']' => in_class = false,
                _ => {}
            }
            out.push(c);
            continue;
        }
        let escaped = chars.next().unwrap_or('\\');
        let class = match escaped {
            'w' => "0-9A-Za-z_",
            'd' => "0-9",
            's' => r" \t\r\n\x0B\x0C",
            'b' => {
                out.push_str(r"(?-u:\b)");
                continue;
            }
            _ => {
                out.extend(['\\', escaped]);
                continue;
            }
        };
        if in_class {
            out.push_str(class);
        } else {
            out.extend(["[", class, "]"]);
        }
    }
    out
}

/// The tokens of `code`, in order and without overlap, each within one line;
/// none for a language without a grammar.
pub(crate) fn tokenize(code: &str, language: &str) -> Vec<(Range<usize>, TokenKind)> {
    let mut tokens = Vec::new();
    let Some(grammar) = grammar(language) else {
        return tokens;
    };
    let mut position = 0;
    while let Some(found) = grammar.regex.captures_at(code, position) {
        let Some((token, paint)) = grammar
            .paints
            .iter()
            .enumerate()
            .find_map(|(i, paint)| Some((found.get(i + 1)?.range(), *paint)))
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
        let kind = match paint {
            Paint::As(kind) => kind,
            Paint::Member if code[..token.start].ends_with("->") => Property,
            Paint::Member if code[..token.start].ends_with("::") => Property,
            Paint::Member | Paint::Plain => continue,
        };
        // One that starts at the end of a line is nothing of that line.
        if token.start < line_end {
            tokens.push((token.start..token.end.min(line_end), kind));
        }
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
        assert_eq!(
            read(r#"{"a\"b" : ["x", -1.5e3, true, null]}"#, "json"),
            [
                (r#""a\"b""#, Property),
                (r#""x""#, TokenKind::String),
                ("-1.5e3", Number),
                ("true", Constant),
                ("null", Constant),
            ]
        );
    }

    #[test]
    fn typescript_tells_calls_and_types_from_names() {
        assert_eq!(
            read("const a$B = await load(`x`, Err); // done", "typescript"),
            [
                ("const", Keyword),
                ("=", Operator),
                ("await", Keyword),
                ("load", Function),
                ("(", Punctuation),
                ("`x`", TokenKind::String),
                (",", Punctuation),
                ("Err", Type),
                (")", Punctuation),
                (";", Punctuation),
                ("// done", Comment),
            ]
        );
    }

    #[test]
    fn rust_tells_lifetimes_from_characters_and_macros_from_calls() {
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
                ("'a'", TokenKind::String),
                (",", Punctuation),
                ("r#\"\"q\"\"#", TokenKind::String),
                (")", Punctuation),
                ("}", Punctuation),
            ]
        );
    }

    #[test]
    fn a_hack_name_is_a_property_only_as_a_member() {
        assert_eq!(
            read("$a->size + size", "hack"),
            [("->", Operator), ("size", Property), ("+", Operator)]
        );
    }

    #[test]
    fn a_token_past_its_line_is_cut_and_the_next_line_starts_afresh() {
        assert_eq!(
            read("/* é\nlet */", "rs"),
            [("/* é", Comment), ("let", Keyword), ("*/", Operator)]
        );
        assert_eq!(read("a\n\n- b", "md"), [("- ", Operator)]);
    }

    /// The parity cases leave these out: JetBrains Mono draws `-->` and
    /// three backticks as one glyph each, which the web side cannot measure.
    #[test]
    fn markup_comments_and_markdown_fences() {
        assert_eq!(
            read("<!-- a --><b>", "html"),
            [("<!-- a -->", Comment), ("<b", Tag), (">", Tag)]
        );
        assert_eq!(
            read("```ts\nlet\n```", "markdown"),
            [("```ts", Keyword), ("```", Keyword)]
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
    fn a_lua_bracket_ends_at_as_many_equals_as_it_started_with() {
        for equals in ["", "=", "==", "==="] {
            let other = if equals.is_empty() { "]=]" } else { "]]" };
            let string = format!("[{equals}[a {other} b]{equals}]");
            assert_eq!(
                read(&format!("{string}, 1"), "lua")[0],
                (string.as_str(), TokenKind::String),
            );
            let comment = format!("--{string}");
            assert_eq!(
                read(&format!("{comment} 1"), "lua"),
                [(comment.as_str(), Comment), ("1", Number)],
            );
        }
    }

    #[test]
    fn every_language_has_a_grammar_that_compiles() {
        for language in LANGUAGES {
            assert!(
                !tokenize("# 1 \"a\": <b c=\"d\"> 'e' `f`", language).is_empty(),
                "{language}"
            );
        }
        assert!(tokenize("let a = 1;", "plaintext").is_empty());
    }
}
