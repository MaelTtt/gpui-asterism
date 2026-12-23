//! What the parser asks of a piece of source text: JavaScript's notion of
//! whitespace, escapes, character references and URL rules (Astryx's
//! `characterReferences.ts`, `url.ts` and `utils/safeUrl.ts`).

use std::{borrow::Cow, collections::HashMap, sync::LazyLock};

/// JavaScript's whitespace: what `trim` removes and `\s` matches.
pub(super) fn is_space(c: char) -> bool {
    matches!(c, '\t'..='\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}'
        | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

pub(super) fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

pub(super) fn trim_start(text: &str) -> &str {
    text.trim_start_matches(is_space)
}

pub(super) fn trim_end(text: &str) -> &str {
    text.trim_end_matches(is_space)
}

pub(super) fn is_blank(text: &str) -> bool {
    text.chars().all(is_space)
}

/// `text` up to the first line terminator: what `.*` matches in JavaScript.
pub(super) fn rest_of_line(text: &str) -> &str {
    text.split(['\n', '\r', '\u{2028}', '\u{2029}'])
        .next()
        .unwrap_or_default()
}

pub(super) fn char_at(text: &str, at: usize) -> Option<char> {
    text.get(at..)?.chars().next()
}

/// How many times `byte` repeats from `at` on.
pub(super) fn run_length(text: &str, at: usize, byte: u8) -> usize {
    text.as_bytes()[at..]
        .iter()
        .take_while(|&&b| b == byte)
        .count()
}

/// The named references of the HTML Standard, one `name=hex[,hex]` a line.
static NAMED: LazyLock<HashMap<&'static str, String>> = LazyLock::new(|| {
    include_str!("references.txt")
        .lines()
        .filter_map(|line| {
            let (name, codes) = line.split_once('=')?;
            let value = codes
                .split(',')
                .filter_map(|hex| char::from_u32(u32::from_str_radix(hex, 16).ok()?))
                .collect();
            Some((name, value))
        })
        .collect()
});

/// The characters the reference at the start of `text` names (`&name;`,
/// `&#digits;`, `&#xhex;`), and its length.
pub(super) fn character_reference(text: &str) -> Option<(Cow<'static, str>, usize)> {
    // The longest name is 31 letters.
    const LONGEST: usize = 40;
    let body = text.strip_prefix('&')?;
    let end = body.bytes().take(LONGEST).position(|b| b == b';')?;
    let body = &body[..end];
    let length = end + 2;
    let code = if let Some(number) = body.strip_prefix('#') {
        let (digits, radix, longest) = match number.strip_prefix(['x', 'X']) {
            Some(hex) => (hex, 16, 6),
            None => (number, 10, 7),
        };
        if digits.is_empty() || digits.len() > longest || !digits.chars().all(|c| c.is_digit(radix))
        {
            return None;
        }
        u32::from_str_radix(digits, radix).ok()?
    } else {
        return NAMED
            .get(body)
            .map(|value| (Cow::Borrowed(value.as_str()), length));
    };
    let c = char::from_u32(code)
        .filter(|&c| c != '\0')
        .unwrap_or(char::REPLACEMENT_CHARACTER);
    Some((Cow::Owned(c.to_string()), length))
}

/// `text` with its backslash escapes and character references resolved.
pub(super) fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(c) = char_at(text, at) {
        if c == '\\'
            && let Some(next) = char_at(text, at + 1)
            && next.is_ascii_punctuation()
        {
            out.push(next);
            at += 2;
        } else if c == '&'
            && let Some((value, length)) = character_reference(&text[at..])
        {
            out.push_str(&value);
            at += length;
        } else {
            out.push(c);
            at += c.len_utf8();
        }
    }
    out
}

/// `url` as a link stores it, without control characters and outer
/// whitespace, or `None` for a scheme Markdown refuses. It refuses every
/// `data:` URL on top of what a [`Citation`](crate::Citation) does.
pub(super) fn safe_url(url: &str) -> Option<String> {
    let kept: String = url.chars().filter(|c| !c.is_ascii_control()).collect();
    let url = trim(&kept);
    let scheme = url.split_once(':').map(|(scheme, _)| scheme);
    let refused = scheme.is_some_and(|scheme| {
        ["javascript", "vbscript", "data"]
            .iter()
            .any(|refused| scheme.eq_ignore_ascii_case(refused))
    });
    (!refused).then(|| url.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_name_characters() {
        let value = |text| character_reference(text).map(|(value, length)| (value.into(), length));
        let named = |value: &str, length| Some((value.to_owned(), length));
        assert_eq!(value("&copy; x"), named("©", 6));
        assert_eq!(value("&#35;"), named("#", 5));
        assert_eq!(value("&#xA9;"), named("©", 6));
        assert_eq!(value("&#0;"), named("\u{fffd}", 4));
        assert_eq!(value("&#xD800;"), named("\u{fffd}", 8));
        assert_eq!(value("&copy"), None);
        assert_eq!(value("&unknown;"), None);
        assert_eq!(value("&#12345678;"), None);
        assert_eq!(value("&#+5;"), None);
    }

    #[test]
    fn unsafe_schemes_are_refused() {
        assert_eq!(safe_url(" /a\tb "), Some("/ab".into()));
        assert_eq!(
            safe_url("https://a.com/x:y"),
            Some("https://a.com/x:y".into())
        );
        for url in [
            "javascript:alert(1)",
            " JAVA\tSCRIPT:x",
            "vbscript:x",
            "data:image/png;base64,x",
        ] {
            assert_eq!(safe_url(url), None, "{url}");
        }
    }
}
