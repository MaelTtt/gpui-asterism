//! Links the addresses written bare in text (GitHub's extended autolinks),
//! as Astryx's `scanAutolinksInText` (`Markdown/parser.ts`).

use std::{ops::Range, sync::LazyLock};

use regex::Regex;

use super::{ast::Inline, text::safe_url};

static ANGLE_URL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<([a-zA-Z][a-zA-Z0-9+.-]*:[^<>\s]*)>").expect("a valid pattern"));
static ANGLE_EMAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"<([A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+)>").expect("a valid pattern")
});
static URL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"https?://[^\s<]+").expect("a valid pattern"));
static WWW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"www\.[^\s<]+").expect("a valid pattern"));
static EMAIL_DOMAIN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+").expect("a valid pattern"));

struct Address {
    range: Range<usize>,
    url: String,
    label: String,
}

/// `nodes` with the addresses in their text linked, but not inside links.
pub(super) fn link_addresses(nodes: Vec<Inline>) -> Vec<Inline> {
    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        match node {
            Inline::Text(text) => split(text, &mut out),
            Inline::Strong(content) => out.push(Inline::Strong(link_addresses(content))),
            Inline::Emphasis(content) => out.push(Inline::Emphasis(link_addresses(content))),
            Inline::Delete(content) => out.push(Inline::Delete(link_addresses(content))),
            node => out.push(node),
        }
    }
    out
}

fn split(text: String, out: &mut Vec<Inline>) {
    let addresses = addresses(&text);
    if addresses.is_empty() {
        out.push(Inline::Text(text));
        return;
    }
    let mut from = 0;
    for Address { range, url, label } in addresses {
        if range.start > from {
            out.push(Inline::Text(text[from..range.start].to_owned()));
        }
        out.push(Inline::Link {
            url,
            content: vec![Inline::Text(label)],
        });
        from = range.end;
    }
    if from < text.len() {
        out.push(Inline::Text(text[from..].to_owned()));
    }
}

fn addresses(text: &str) -> Vec<Address> {
    let mut found = Vec::new();
    for matched in ANGLE_URL.captures_iter(text) {
        let (whole, [url]) = matched.extract();
        let start = matched.get(0).map_or(0, |m| m.start());
        if let Some(safe) = safe_url(url) {
            found.push(Address {
                range: start..start + whole.len(),
                url: safe,
                label: url.to_owned(),
            });
        }
    }
    for matched in ANGLE_EMAIL.captures_iter(text) {
        let (whole, [email]) = matched.extract();
        let start = matched.get(0).map_or(0, |m| m.start());
        found.push(email_address(start..start + whole.len(), email));
    }
    for matched in URL.find_iter(text) {
        let before = &text[..matched.start()];
        if continues_word(before) || before.ends_with("](") {
            continue;
        }
        push_bare(matched.start(), matched.as_str(), "", &mut found);
    }
    for matched in WWW.find_iter(text) {
        let before = &text[..matched.start()];
        if continues_word(before) || before.ends_with("://") {
            continue;
        }
        push_bare(matched.start(), matched.as_str(), "http://", &mut found);
    }
    push_emails(text, &mut found);

    // The first of the overlapping ones: `<https://a.com>` over what it holds.
    found.sort_by_key(|address| address.range.start);
    let mut end = 0;
    found.retain(|address| {
        let kept = address.range.start >= end;
        if kept {
            end = address.range.end;
        }
        kept
    });
    found
}

fn email_address(range: Range<usize>, email: &str) -> Address {
    Address {
        range,
        url: format!("mailto:{email}"),
        label: email.to_owned(),
    }
}

fn push_bare(start: usize, text: &str, scheme: &str, found: &mut Vec<Address>) {
    let label = without_trailing_punctuation(text);
    if !label.is_empty() {
        let url = format!("{scheme}{label}");
        found.push(Address {
            range: start..start + label.len(),
            url: safe_url(&url).unwrap_or(url),
            label: label.to_owned(),
        });
    }
}

/// Whether what follows `before` is the tail of a longer token.
fn continues_word(before: &str) -> bool {
    before
        .bytes()
        .next_back()
        .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'/' || b == b'=')
}

/// `url` without the punctuation that ends its sentence, or a `)` it does
/// not open.
fn without_trailing_punctuation(url: &str) -> &str {
    let count = |byte| url.bytes().filter(|&b| b == byte).count();
    let open = count(b'(');
    let mut close = count(b')');
    let mut end = url.len();
    while let Some(&byte) = url.as_bytes()[..end].last() {
        match byte {
            b'?' | b'!' | b'.' | b',' | b':' | b'*' | b'_' | b'~' => end -= 1,
            b')' if close > open => {
                close -= 1;
                end -= 1;
            }
            _ => break,
        }
    }
    &url[..end]
}

fn push_emails(text: &str, found: &mut Vec<Address>) {
    let is_local = |b: u8| b.is_ascii_alphanumeric() || b"._%+-".contains(&b);
    let mut consumed = 0;
    for (at, _) in text.match_indices('@') {
        let local = text.as_bytes()[consumed.min(at)..at]
            .iter()
            .rev()
            .take_while(|&&b| is_local(b))
            .count();
        let Some(domain) = EMAIL_DOMAIN.find(&text[at + 1..]).filter(|_| local > 0) else {
            continue;
        };
        let (start, end) = (at - local, at + 1 + domain.len());
        consumed = end;
        let before = &text[..start];
        let continues = before
            .bytes()
            .next_back()
            .is_some_and(|b| is_local(b) || b == b'@');
        if continues || before.ends_with("mailto:") {
            continue;
        }
        found.push(email_address(start..end, &text[start..end]));
    }
}
