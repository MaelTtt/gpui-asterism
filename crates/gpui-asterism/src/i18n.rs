//! Built-in text in the app's language, as Astryx's translator gives it.
//!
//! Astryx names every string a component shows or announces with a message
//! key (`@astryx.banner.expand`) and ships its English and its translations
//! as ICU MessageFormat patterns. Components here look their text up with
//! [`translate`]: the app's translator, set with [`set_translator`], answers
//! first; then Astryx's catalog for the locale set with [`set_locale`]
//! (Astryx's 30 translations and its `pseudo` locale are bundled); then
//! Astryx's English. Plural categories and numbers follow the locale's
//! rules, the English fallback's too.
//!
//! ```no_run
//! # use gpui_asterism::{App, i18n};
//! # fn setup(cx: &mut App) {
//! i18n::set_locale(cx, "fr-FR");
//! // An app's own wording wins over the bundled catalog.
//! i18n::set_translator(cx, |message, _| match message.key {
//!     "@astryx.banner.expand" => Some(message.format("Déplier")),
//!     _ => None,
//! });
//! # }
//! ```

use std::rc::Rc;

use gpui::{App, Global, SharedString};

/// A value a message formats: text, or a number that plural and `number`
/// arguments read.
#[derive(Clone, Debug, PartialEq)]
pub enum MessageArg {
    Text(SharedString),
    Number(f64),
}

impl From<&str> for MessageArg {
    fn from(text: &str) -> Self {
        Self::Text(SharedString::from(text.to_owned()))
    }
}

impl From<SharedString> for MessageArg {
    fn from(text: SharedString) -> Self {
        Self::Text(text)
    }
}

impl From<String> for MessageArg {
    fn from(text: String) -> Self {
        Self::Text(text.into())
    }
}

macro_rules! number_args {
    ($($ty:ty),*) => {$(
        impl From<$ty> for MessageArg {
            fn from(n: $ty) -> Self {
                Self::Number(n as f64)
            }
        }
    )*};
}

number_args!(i32, i64, u32, u64, usize, f32, f64);

/// A message a component asks for: Astryx's key, the values its pattern
/// names, and the locale it is wanted in (a BCP 47 tag, `"en"` unless the
/// app set one with [`set_locale`]).
#[derive(Clone, Copy, Debug)]
pub struct Message<'a> {
    pub key: &'a str,
    pub args: &'a [(&'a str, MessageArg)],
    pub locale: &'a str,
}

impl Message<'_> {
    /// Astryx's English pattern for the key, in ICU MessageFormat, for the
    /// keys the ported components use.
    #[must_use]
    pub fn english_pattern(&self) -> Option<&'static str> {
        english_pattern(self.key)
    }

    /// The message in English, as Astryx's English fallback formats it with
    /// English rules; the key itself when Astryx ships no English for it.
    #[must_use]
    pub fn english(&self) -> SharedString {
        match self.english_pattern() {
            Some(pattern) => format_static(pattern, self.args, &Rules::ENGLISH),
            None => SharedString::from(self.key.to_owned()),
        }
    }

    /// Astryx's pattern for the key in the message's locale: its bundled
    /// catalog's (falling back from `pt-BR` to `pt`), else the English.
    #[must_use]
    pub fn pattern(&self) -> Option<&'static str> {
        catalog_pattern(self.locale, self.key).or_else(|| self.english_pattern())
    }

    /// The message as Astryx gives it in the message's locale: the bundled
    /// translation or the English, formatted with the locale's plural and
    /// number rules; the key itself when Astryx ships neither.
    #[must_use]
    pub fn bundled(&self) -> SharedString {
        match self.pattern() {
            Some(pattern) => format_static(pattern, self.args, &rules(self.locale)),
            None => SharedString::from(self.key.to_owned()),
        }
    }

    /// Formats `pattern`, an app's own ICU MessageFormat text for the key,
    /// with the message's arguments and its locale's rules.
    #[must_use]
    pub fn format(&self, pattern: &str) -> SharedString {
        format(pattern, self.args, &rules(self.locale)).into()
    }
}

fn english_pattern(key: &str) -> Option<&'static str> {
    lookup(crate::tokens::ENGLISH_MESSAGES, key).or_else(|| lookup(OWN_MESSAGES, key))
}

/// The text of components Astryx has no counterpart of, in English only: an
/// app in another language gives it with [`set_translator`]. Sorted by key.
const OWN_MESSAGES: &[(&str, &str)] = &[
    ("@asterism.textMenu.copy", "Copy"),
    ("@asterism.textMenu.copyLink", "Copy link"),
    ("@asterism.textMenu.cut", "Cut"),
    ("@asterism.textMenu.paste", "Paste"),
    ("@asterism.textMenu.selectAll", "Select all"),
    ("@asterism.titleBar.close", "Close"),
    ("@asterism.titleBar.maximize", "Maximize"),
    ("@asterism.titleBar.minimize", "Minimize"),
    ("@asterism.titleBar.restore", "Restore"),
];

fn lookup(messages: &'static [(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    messages
        .binary_search_by(|(k, _)| (*k).cmp(key))
        .ok()
        .map(|i| messages[i].1)
}

/// A plain message is its own text, which needs no copy.
fn format_static(
    pattern: &'static str,
    args: &[(&str, MessageArg)],
    rules: &Rules,
) -> SharedString {
    if pattern.contains(['{', '\'']) {
        format(pattern, args, rules).into()
    } else {
        SharedString::new_static(pattern)
    }
}

/// Whether two locale tags (or subtag runs) are the same, ignoring case and
/// taking `_` for `-`.
fn same_tag(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes().zip(b.bytes()).all(|(x, y)| {
            let norm = |c: u8| {
                if c == b'_' {
                    b'-'
                } else {
                    c.to_ascii_lowercase()
                }
            };
            norm(x) == norm(y)
        })
}

/// The bundled catalog for `locale`, as Astryx's `resolveLocaleChain` walks
/// it: the tag, then the tag without its last subtag, and so on. A bare
/// language also finds the first catalog of that language (`fr` finds
/// `fr-FR`, `pt` finds `pt-BR`, `zh` finds `zh-CN`), which Astryx leaves to
/// how the app names its catalogs.
fn catalog(locale: &str) -> Option<&'static [(&'static str, &'static str)]> {
    find_for_locale(crate::tokens::LOCALE_MESSAGES, |(tag, _)| tag, locale)
        .map(|(_, messages)| *messages)
}

/// The item of `items` for `locale`, found along its chain as
/// [`catalog`] finds a catalog; `tag` names an item's locale.
pub(crate) fn find_for_locale<T>(
    items: &'static [T],
    tag: impl Fn(&T) -> &str,
    locale: &str,
) -> Option<&'static T> {
    let mut wanted = locale;
    loop {
        if let Some(item) = items.iter().find(|item| same_tag(tag(item), wanted)) {
            return Some(item);
        }
        match wanted.rfind(['-', '_']) {
            Some(cut) => wanted = &wanted[..cut],
            None => break,
        }
    }
    items.iter().find(|item| {
        tag(item)
            .split_once('-')
            .is_some_and(|(language, _)| same_tag(language, wanted))
    })
}

fn catalog_pattern(locale: &str, key: &str) -> Option<&'static str> {
    catalog(locale).and_then(|messages| lookup(messages, key))
}

type TranslateFn = Rc<dyn Fn(&Message<'_>, &App) -> Option<SharedString>>;

struct Translator(TranslateFn);

impl Global for Translator {}

struct Locale(SharedString);

impl Global for Locale {}

/// Sets the app's translator, which [`translate`] asks first for each
/// message, and redraws the windows. It returns the text for a key it
/// knows, formatted with the message's arguments ([`Message::format`]
/// applies the locale's rules), and `None` for one it does not, which then
/// shows in Astryx's bundled translation or English.
pub fn set_translator(
    cx: &mut App,
    translate: impl Fn(&Message<'_>, &App) -> Option<SharedString> + 'static,
) {
    cx.set_global(Translator(Rc::new(translate)));
    cx.refresh_windows();
}

/// Sets the locale components show their text in, a BCP 47 tag such as
/// `"fr-FR"`, `"pt-BR"` or `"ja"`, and redraws the windows. A locale
/// without a bundled catalog shows Astryx's English, with the locale's
/// plural and number rules where this crate knows them.
pub fn set_locale(cx: &mut App, locale: impl Into<SharedString>) {
    cx.set_global(Locale(locale.into()));
    cx.refresh_windows();
}

/// The locale set with [`set_locale`]; `"en"` by default.
#[must_use]
pub fn locale(cx: &App) -> &str {
    cx.try_global::<Locale>()
        .map_or("en", |locale| locale.0.as_ref())
}

/// The locales with Astryx's text bundled: `en`, its translations and
/// `pseudo`.
pub fn locales() -> impl Iterator<Item = &'static str> {
    std::iter::once("en").chain(crate::tokens::LOCALE_MESSAGES.iter().map(|(tag, _)| *tag))
}

/// The text for Astryx's message `key` with `args`: the app's translation
/// (see [`set_translator`]), else Astryx's for the locale (see
/// [`set_locale`]).
pub fn translate(cx: &App, key: &str, args: &[(&str, MessageArg)]) -> SharedString {
    let message = Message {
        key,
        args,
        locale: locale(cx),
    };
    cx.try_global::<Translator>()
        .map(|translator| translator.0.clone())
        .and_then(|translate| translate(&message, cx))
        .unwrap_or_else(|| message.bundled())
}

/// Joins `items` as a list in `locale`, as `Intl.ListFormat` writes a narrow
/// conjunction for Astryx's locales: `a, b, c` in English, `a, b und c` in
/// German. English's for any other.
pub(crate) fn join_list(locale: &str, items: &[SharedString]) -> String {
    join_list_as(locale, items, SharedString::clone)
}

/// [`join_list`] with each item written as `shown` makes it, which the words
/// between them do not depend on.
pub(crate) fn join_list_as(
    locale: &str,
    items: &[SharedString],
    shown: impl Fn(&SharedString) -> SharedString,
) -> String {
    let mut subtags = locale.split(['-', '_']);
    let language = subtags.next().unwrap_or_default().to_ascii_lowercase();
    let traditional = subtags.any(|s| {
        ["TW", "HK", "MO", "Hant"]
            .iter()
            .any(|t| s.eq_ignore_ascii_case(t))
    });
    let Some((last, rest)) = items.split_last() else {
        return String::new();
    };
    let Some((first, middle)) = rest.split_first() else {
        return shown(last).to_string();
    };
    // The separator between items, and the one before the last.
    let (comma, conjunction) = match language.as_str() {
        "af" if middle.is_empty() => (", ", " en "),
        "ar" => (" و", " و"),
        "ca" | "pl" => (", ", " i "),
        "da" | "nb" | "nn" | "no" => (", ", " og "),
        "de" => (", ", " und "),
        "es" if spanish_e(last) => (", ", " e "),
        "es" => (", ", " y "),
        "fa" => ("،\u{200f} ", "،\u{200f} "),
        "fi" => (", ", " ja "),
        "he" if last.starts_with(|c| ('\u{590}'..='\u{5ff}').contains(&c)) => (", ", " ו"),
        "he" => (", ", " ו-"),
        "hu" => (", ", " és "),
        "it" => (", ", " e "),
        "ja" => ("、", "、"),
        "ko" => (", ", " 및 "),
        "sr" => (", ", " и "),
        "zh" if traditional && !middle.is_empty() => ("、", "和"),
        "zh" => ("、", "、"),
        _ => (", ", ", "),
    };
    let mut out = shown(first).to_string();
    for item in middle {
        out.push_str(comma);
        out.push_str(&shown(item));
    }
    out.push_str(conjunction);
    out.push_str(&shown(last));
    out
}

/// Whether Spanish writes "e" for "y" before `word`: one that starts with
/// the sound "i", so not "hia" or "hie".
fn spanish_e(word: &str) -> bool {
    let mut letters = word.chars().map(|c| c.to_ascii_lowercase());
    match letters.next() {
        Some('i') => true,
        Some('h') => letters.next() == Some('i') && !matches!(letters.next(), Some('a' | 'e')),
        _ => false,
    }
}

/// The CLDR plural operands of a number as formatted (at most three
/// decimals): `n` its absolute value, `i` its integer digits, `v` its
/// count of visible fraction digits and `f` those digits.
#[derive(Clone, Copy)]
struct Operands {
    n: f64,
    i: u64,
    v: u32,
    f: u64,
}

impl Operands {
    fn of(n: f64) -> Self {
        let n = ((n * 1000.0).round() / 1000.0).abs();
        let digits = plain_digits(n);
        let fraction = digits.split_once('.').map_or("", |(_, f)| f);
        Self {
            n,
            i: n.trunc() as u64,
            v: fraction.len() as u32,
            f: fraction.parse().unwrap_or(0),
        }
    }
}

/// How a locale formats: its plural categories, digit group and decimal
/// separators, the fewest integer digits that get grouped, its minus sign
/// and its zero digit (the rest follow it).
struct Rules {
    plural: fn(Operands) -> &'static str,
    ordinal: fn(f64) -> &'static str,
    group: char,
    decimal: char,
    min_grouping: usize,
    minus: &'static str,
    zero: char,
}

impl Rules {
    const ENGLISH: Self = Self {
        plural: one_if_integer_one,
        ordinal: english_ordinal,
        group: ',',
        decimal: '.',
        min_grouping: 1,
        minus: "-",
        zero: '0',
    };
}

/// The digit group and decimal separators `locale` writes numbers with.
pub(crate) fn number_separators(locale: &str) -> (char, char) {
    let rules = rules(locale);
    (rules.group, rules.decimal)
}

/// The rules of `locale`'s language (and region, for European Portuguese),
/// as `Intl` gives them for Astryx's locales; English's for any other.
/// Ordinal categories are English's only: no ported message uses them in
/// another language.
fn rules(locale: &str) -> Rules {
    let mut subtags = locale.split(['-', '_']);
    let language = subtags.next().unwrap_or_default().to_ascii_lowercase();
    let portugal = language == "pt" && subtags.any(|s| s.eq_ignore_ascii_case("PT"));
    const POINT: (char, char) = (',', '.');
    const COMMA: (char, char) = ('.', ',');
    const SPACE: (char, char) = ('\u{a0}', ',');
    let (plural, (group, decimal)): (fn(Operands) -> &'static str, _) = match language.as_str() {
        "en" => return Rules::ENGLISH,
        "ja" | "ko" | "zh" => (other, POINT),
        "vi" => (other, COMMA),
        "de" | "nl" => (one_if_integer_one, COMMA),
        "fi" | "sv" => (one_if_integer_one, SPACE),
        "af" | "hu" | "no" | "nb" | "nn" => (one_if_one, SPACE),
        "el" | "tr" => (one_if_one, COMMA),
        "da" => (danish, COMMA),
        "he" => (hebrew, POINT),
        "ca" | "es" | "it" => (romance, COMMA),
        "pt" if portugal => (romance, SPACE),
        "pt" => (french, COMMA),
        "fr" => (french, ('\u{202f}', ',')),
        "ro" => (romanian, COMMA),
        "sr" => (serbian, COMMA),
        "cs" => (czech, SPACE),
        "pl" => (polish, SPACE),
        "ru" | "uk" => (east_slavic, SPACE),
        "ar" => (arabic, ('\u{66c}', '\u{66b}')),
        "fa" => (persian, ('\u{66c}', '\u{66b}')),
        _ => return Rules::ENGLISH,
    };
    Rules {
        plural,
        ordinal: |_| "other",
        group,
        decimal,
        min_grouping: if portugal || matches!(language.as_str(), "es" | "it" | "hu" | "pl") {
            2
        } else {
            1
        },
        minus: match language.as_str() {
            "fi" | "no" | "nb" | "nn" | "sv" => "\u{2212}",
            "ar" => "\u{61c}-",
            "fa" => "\u{200e}\u{2212}",
            "he" => "\u{200e}-",
            _ => "-",
        },
        zero: match language.as_str() {
            "ar" => '\u{660}',
            "fa" => '\u{6f0}',
            _ => '0',
        },
    }
}
fn other(_: Operands) -> &'static str {
    "other"
}

/// English, German, Dutch, Swedish, Finnish: `one` for 1 without decimals.
fn one_if_integer_one(o: Operands) -> &'static str {
    if o.i == 1 && o.v == 0 { "one" } else { "other" }
}

/// Afrikaans, Greek, Hungarian, Norwegian, Turkish: `one` for 1.
fn one_if_one(o: Operands) -> &'static str {
    if o.n == 1.0 { "one" } else { "other" }
}

/// `one` from 0 to 1, decimals included.
fn persian(o: Operands) -> &'static str {
    if o.i == 0 || o.n == 1.0 {
        "one"
    } else {
        "other"
    }
}

fn danish(o: Operands) -> &'static str {
    if o.n == 1.0 || (o.f != 0 && o.i <= 1) {
        "one"
    } else {
        "other"
    }
}

fn hebrew(o: Operands) -> &'static str {
    match (o.i, o.v) {
        (1, 0) => "one",
        (0, v) if v != 0 => "one",
        (2, 0) => "two",
        _ => "other",
    }
}

/// A million and its exact multiples, which Romance languages call `many`.
fn millions(o: Operands) -> bool {
    o.v == 0 && o.i != 0 && o.i.is_multiple_of(1_000_000)
}

/// Catalan, Spanish, Italian, European Portuguese.
fn romance(o: Operands) -> &'static str {
    if o.i == 1 && o.v == 0 {
        "one"
    } else if millions(o) {
        "many"
    } else {
        "other"
    }
}

/// French, Brazilian Portuguese: `one` for 0 and 1 and the fractions
/// between.
fn french(o: Operands) -> &'static str {
    if o.i <= 1 {
        "one"
    } else if millions(o) {
        "many"
    } else {
        "other"
    }
}

fn romanian(o: Operands) -> &'static str {
    let r = o.i % 100;
    if o.i == 1 && o.v == 0 {
        "one"
    } else if o.v != 0 || o.n == 0.0 || (1..=19).contains(&r) {
        "few"
    } else {
        "other"
    }
}

/// `one` and `few` by the last digits of `d`, as Slavic languages count.
fn slavic(d: u64) -> Option<&'static str> {
    match (d % 10, d % 100) {
        (1, r) if r != 11 => Some("one"),
        (2..=4, r) if !(12..=14).contains(&r) => Some("few"),
        _ => None,
    }
}

fn serbian(o: Operands) -> &'static str {
    let integer = (o.v == 0).then(|| slavic(o.i)).flatten();
    integer
        .or_else(|| slavic(o.f).filter(|_| o.v != 0))
        .unwrap_or("other")
}

fn czech(o: Operands) -> &'static str {
    match (o.i, o.v) {
        (1, 0) => "one",
        (2..=4, 0) => "few",
        (_, v) if v != 0 => "many",
        _ => "other",
    }
}

fn polish(o: Operands) -> &'static str {
    if o.v != 0 {
        return "other";
    }
    if o.i == 1 {
        return "one";
    }
    match slavic(o.i) {
        Some("few") => "few",
        _ => "many",
    }
}

/// Russian, Ukrainian.
fn east_slavic(o: Operands) -> &'static str {
    if o.v != 0 {
        return "other";
    }
    slavic(o.i).unwrap_or("many")
}

fn arabic(o: Operands) -> &'static str {
    if o.v != 0 {
        return "other";
    }
    match (o.i, o.i % 100) {
        (0, _) => "zero",
        (1, _) => "one",
        (2, _) => "two",
        (_, 3..=10) => "few",
        (_, 11..=99) => "many",
        _ => "other",
    }
}

/// Formats an ICU MessageFormat `pattern` with `rules`: `{name}`,
/// `{name, number}` with digit groups, `{name, plural, …}` and
/// `{name, selectordinal, …}` with the locale's categories (`=n` first,
/// `#` for the number) and `{name, select, …}`. An argument the pattern
/// names but `args` lacks shows as its `{name}`.
fn format(pattern: &str, args: &[(&str, MessageArg)], rules: &Rules) -> String {
    let mut out = String::new();
    write_pattern(pattern, args, None, rules, &mut out);
    out
}

#[cfg(test)]
fn format_english(pattern: &str, args: &[(&str, MessageArg)]) -> String {
    format(pattern, args, &Rules::ENGLISH)
}
/// Writes `pattern`; `hash` is the number a plural branch's `#` shows.
fn write_pattern(
    pattern: &str,
    args: &[(&str, MessageArg)],
    hash: Option<f64>,
    rules: &Rules,
    out: &mut String,
) {
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\'' => i = quoted(&chars, i, hash.is_some(), out),
            '#' if hash.is_some() => {
                out.push_str(&number(hash.unwrap_or_default(), rules));
                i += 1;
            }
            '{' => {
                let end = closing_brace(&chars, i);
                let inner: String = chars[i + 1..end].iter().collect();
                write_argument(&inner, args, rules, out);
                i = end + 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
}

/// ICU's apostrophe rules from the `'` at `i`: `''` is an apostrophe, a
/// `'` before syntax (a brace, or `#` in a plural branch) quotes up to the
/// next lone `'`, and any other `'` is itself. Returns where to go on.
fn quoted(chars: &[char], i: usize, in_plural: bool, out: &mut String) -> usize {
    let starts_quote = match chars.get(i + 1) {
        Some('\'') => {
            out.push('\'');
            return i + 2;
        }
        Some('{' | '}') => true,
        Some('#') => in_plural,
        _ => false,
    };
    if !starts_quote {
        out.push('\'');
        return i + 1;
    }
    let mut j = i + 1;
    while j < chars.len() {
        if chars[j] == '\'' {
            if chars.get(j + 1) == Some(&'\'') {
                out.push('\'');
                j += 2;
                continue;
            }
            return j + 1;
        }
        out.push(chars[j]);
        j += 1;
    }
    j
}

/// The `}` closing the `{` at `open`, past nested arguments and quoted
/// text; the pattern's end when it is not closed.
fn closing_brace(chars: &[char], open: usize) -> usize {
    let mut depth = 0;
    let mut quoting = false;
    let mut i = open;
    while i < chars.len() {
        match chars[i] {
            '\'' if chars.get(i + 1) == Some(&'\'') => i += 1,
            '\'' if quoting || matches!(chars.get(i + 1), Some('{' | '}')) => quoting = !quoting,
            '{' if !quoting => depth += 1,
            '}' if !quoting => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
        i += 1;
    }
    chars.len()
}

fn write_argument(inner: &str, args: &[(&str, MessageArg)], rules: &Rules, out: &mut String) {
    let (name, rest) = inner.split_once(',').unwrap_or((inner, ""));
    let name = name.trim();
    let Some(value) = args.iter().find(|(n, _)| *n == name).map(|(_, v)| v) else {
        out.push('{');
        out.push_str(name);
        out.push('}');
        return;
    };
    let (kind, style) = rest.split_once(',').unwrap_or((rest, ""));
    match (kind.trim(), value) {
        ("plural" | "selectordinal", MessageArg::Number(n)) => {
            let ordinal = kind.trim() == "selectordinal";
            let (offset, branches) = plural_offset(style);
            let n = n - offset;
            let category = if ordinal {
                (rules.ordinal)(n)
            } else {
                (rules.plural)(Operands::of(n))
            };
            let exact = format!("={}", plain_digits(n + offset));
            let branches = branches_of(branches);
            let branch = branches
                .iter()
                .find(|(selector, _)| *selector == exact)
                .or_else(|| branches.iter().find(|(selector, _)| *selector == category))
                .or_else(|| branches.iter().find(|(selector, _)| *selector == "other"));
            if let Some((_, message)) = branch {
                write_pattern(message, args, Some(n), rules, out);
            }
        }
        ("select", value) => {
            let text = match value {
                MessageArg::Text(text) => text.to_string(),
                MessageArg::Number(n) => plain_digits(*n),
            };
            let branches = branches_of(style);
            let branch = branches
                .iter()
                .find(|(selector, _)| *selector == text)
                .or_else(|| branches.iter().find(|(selector, _)| *selector == "other"));
            if let Some((_, message)) = branch {
                write_pattern(message, args, None, rules, out);
            }
        }
        (_, MessageArg::Number(n)) => {
            out.push_str(&number_in(*n, &NumberStyle::parse(style), rules));
        }
        (_, MessageArg::Text(text)) => out.push_str(text),
    }
}

/// What a `{n, number, ::skeleton}` asks of the number.
#[derive(Default)]
struct NumberStyle {
    /// Exactly this many decimals (`.0`, `.00`), or at most three.
    decimals: Option<usize>,
    /// No digit groups (`group-off`).
    ungrouped: bool,
}

impl NumberStyle {
    /// Reads the parts of an ICU number skeleton that Astryx's messages use.
    fn parse(style: &str) -> Self {
        let mut out = Self::default();
        let Some(skeleton) = style.trim().strip_prefix("::") else {
            return out;
        };
        for part in skeleton.split_whitespace() {
            match part.strip_prefix('.') {
                Some(zeros) if zeros.bytes().all(|b| b == b'0') => out.decimals = Some(zeros.len()),
                _ => out.ungrouped |= part == "group-off",
            }
        }
        out
    }
}

/// A plural's `offset:n` and the branches after it.
fn plural_offset(style: &str) -> (f64, &str) {
    let style = style.trim_start();
    if let Some(rest) = style.strip_prefix("offset:") {
        let rest = rest.trim_start();
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        return (rest[..end].parse().unwrap_or(0.0), &rest[end..]);
    }
    (0.0, style)
}

/// The `selector {message}` pairs of a plural or select.
fn branches_of(style: &str) -> Vec<(String, String)> {
    let chars: Vec<char> = style.chars().collect();
    let mut branches = Vec::new();
    let mut i = 0;
    loop {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let start = i;
        while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '{' {
            i += 1;
        }
        let selector: String = chars[start..i].iter().collect();
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if selector.is_empty() || chars.get(i) != Some(&'{') {
            return branches;
        }
        let end = closing_brace(&chars, i);
        branches.push((
            selector,
            chars[i + 1..end.min(chars.len())].iter().collect(),
        ));
        i = end + 1;
    }
}

/// English's ordinal categories (1st, 2nd, 3rd, 4th; 11th to 13th).
fn english_ordinal(n: f64) -> &'static str {
    if n.fract() != 0.0 {
        return "other";
    }
    let n = n.abs();
    match (n % 10.0, n % 100.0) {
        (1.0, r) if r != 11.0 => "one",
        (2.0, r) if r != 12.0 => "two",
        (3.0, r) if r != 13.0 => "few",
        _ => "other",
    }
}

/// The CLDR plural category `locale` picks for `n` ("one", "few", "other").
pub(crate) fn plural_category(locale: &str, n: f64) -> &'static str {
    (rules(locale).plural)(Operands::of(n))
}

/// `n` as `Intl.NumberFormat` writes it in `locale`.
pub(crate) fn format_number(locale: &str, n: f64) -> String {
    number(n, &rules(locale))
}

/// `n` as `Intl.NumberFormat` writes it in the locale of `rules`: digit
/// groups of three (from `min_grouping` integer digits on), at most three
/// decimals, and the locale's separators and digits.
fn number(n: f64, rules: &Rules) -> String {
    number_in(n, &NumberStyle::default(), rules)
}

/// [`number`] with the decimals and grouping `style` asks for.
fn number_in(n: f64, style: &NumberStyle, rules: &Rules) -> String {
    let power = 10_f64.powi(style.decimals.unwrap_or(3) as i32);
    let rounded = (n * power).round() / power;
    let digits = match style.decimals {
        Some(decimals) => format!("{:.decimals$}", rounded.abs()),
        None => plain_digits(rounded.abs()),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((&digits, ""));
    let digit = |c: char| match c.to_digit(10) {
        Some(d) => char::from_u32(rules.zero as u32 + d).unwrap_or(c),
        None => c,
    };
    let grouped = !style.ungrouped && whole.len() >= 4 && whole.len() >= 3 + rules.min_grouping;
    let mut out = String::new();
    if rounded < 0.0 {
        out.push_str(rules.minus);
    }
    for (i, c) in whole.chars().enumerate() {
        if grouped && i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(rules.group);
        }
        out.push(digit(c));
    }
    if !fraction.is_empty() {
        out.push(rules.decimal);
        out.extend(fraction.chars().map(digit));
    }
    out
}

/// `n` in `locale`'s digits and decimal mark, without digit groups and with
/// all its decimals.
pub(crate) fn plain_number(locale: &str, n: f64) -> String {
    let rules = rules(locale);
    let ascii = plain_digits(n.abs());
    let digits = ascii.chars().map(|c| match c.to_digit(10) {
        Some(digit) => char::from_u32(rules.zero as u32 + digit).unwrap_or(c),
        None => rules.decimal,
    });
    let sign = if n < 0.0 { rules.minus } else { "" };
    sign.chars().chain(digits).collect()
}

/// `n` in ASCII digits without a trailing `.0`.
fn plain_digits(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{n:.0}")
    } else {
        format!("{n}")
    }
}

/// A unit of an elapsed duration ([`elapsed_duration`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DurationUnit {
    Hour,
    Minute,
    Second,
}

/// A compact elapsed duration as Astryx's `formatElapsedDuration` writes it
/// with `Intl` in `locale`: one or two parts, largest unit first, each in
/// the narrow unit style, the second with two digits, joined as a narrow
/// unit list (en: `[(Minute, 2), (Second, 8)]` is "2m 08s"). Astryx's
/// locales only; any other writes it as English does.
pub(crate) fn elapsed_duration(locale: &str, parts: &[(DurationUnit, u64)]) -> String {
    debug_assert!(
        parts.len() <= 2,
        "a narrow unit list of three joins otherwise"
    );
    let rules = rules(locale);
    let (units, joiner) = duration_units(locale);
    let written: Vec<String> = parts
        .iter()
        .enumerate()
        .map(|(i, &(unit, n))| {
            let digits: String = format!("{n:0width$}", width = if i > 0 { 2 } else { 1 })
                .chars()
                .map(|c| {
                    c.to_digit(10)
                        .and_then(|d| char::from_u32(rules.zero as u32 + d))
                        .unwrap_or(c)
                })
                .collect();
            let category = (rules.plural)(Operands::of(n as f64));
            let pattern = match unit {
                // Turkish alone writes an hour by its plural category.
                DurationUnit::Hour if units[0] == TURKISH_HOUR && category != "one" => "{0}s",
                DurationUnit::Hour => units[0],
                DurationUnit::Minute => units[1],
                DurationUnit::Second => units[2],
            };
            pattern.replace("{0}", &digits)
        })
        .collect();
    written.join(joiner)
}

const TURKISH_HOUR: &str = "{0} sa";

/// `locale`'s narrow hour, minute and second patterns and the text between
/// the two items of a narrow unit list, as `Intl` gives them.
fn duration_units(locale: &str) -> ([&'static str; 3], &'static str) {
    let mut subtags = locale.split(['-', '_']);
    let language = subtags.next().unwrap_or_default().to_ascii_lowercase();
    let rest: Vec<String> = subtags.map(str::to_ascii_lowercase).collect();
    let has = |tag: &str| rest.iter().any(|s| s == tag);
    const LATIN: [&str; 3] = ["{0}h", "{0}min", "{0}s"];
    match language.as_str() {
        "af" => (["{0} u.", "{0} min.", "{0} s."], " "),
        "ar" => (["{0} س", "{0} د", "{0} ث"], " و"),
        "ca" => (["{0} h", "{0} min", "{0} s"], " i "),
        "pl" => (["{0} h", "{0} min", "{0} s"], " i "),
        "cs" => (["{0} h", "{0} m", "{0} s"], " "),
        "da" => (["{0} t", "{0} m", "{0} s"], " og "),
        "de" => (["{0}h", "{0} Min.", "{0} Sek."], ", "),
        "el" => (["{0} ώ", "{0} λ", "{0} δ"], " "),
        "es" | "fr" | "it" => (LATIN, " "),
        "fi" => (["{0}t", "{0}min", "{0}s"], " "),
        "he" => (["{0} שע׳", "{0} דק׳", "{0} שנ׳"], " "),
        "hu" => (["{0} ó", "{0} p", "{0} mp"], " és "),
        "ja" => (["{0}h", "{0}m", "{0}s"], ""),
        "ko" => (["{0}시간", "{0}분", "{0}초"], " "),
        "nl" => (["{0} u", "{0} m", "{0} s"], ", "),
        "no" | "nb" | "nn" => (["{0}t", "{0}m", "{0}s"], ", "),
        "pt" if has("pt") => (["{0} h", "{0} min", "{0} s"], " e "),
        "pt" => (["{0} h", "{0} min", "{0} s"], " "),
        "ro" => (["{0} h", "{0} m", "{0} s"], ", "),
        "ru" => (["{0} ч", "{0} мин", "{0} с"], " "),
        "sr" => (["{0} ч", "{0} м", "{0} с"], " и "),
        "tr" => ([TURKISH_HOUR, "{0}d", "{0}sn"], " "),
        "uk" => (["{0}г", "{0}х", "{0}с"], " і "),
        "vi" => (["{0} giờ", "{0} phút", "{0} giây"], " "),
        "zh" if has("tw") || has("hk") || has("mo") || has("hant") => {
            (["{0} 小時", "{0} 分鐘", "{0} 秒"], "")
        }
        "zh" => (["{0}小时", "{0}分钟", "{0}秒"], ""),
        _ => (["{0}h", "{0}m", "{0}s"], " "),
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn english(key: &str, args: &[(&str, MessageArg)]) -> String {
        Message {
            key,
            args,
            locale: "en",
        }
        .english()
        .to_string()
    }

    #[test]
    fn english_messages_are_sorted_for_lookup() {
        let keys: Vec<_> = crate::tokens::ENGLISH_MESSAGES
            .iter()
            .map(|(k, _)| *k)
            .collect();
        assert!(keys.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn formats_astryx_english() {
        assert_eq!(english("@astryx.banner.expand", &[]), "Expand");
        assert_eq!(
            english(
                "@astryx.banner.dismissTitled",
                &[
                    ("dismiss", "Dismiss".into()),
                    ("title", "Upload failed".into())
                ]
            ),
            "Dismiss Upload failed"
        );
        assert_eq!(
            english(
                "@astryx.textArea.counter",
                &[("count", 1234.into()), ("limit", 2000.into())]
            ),
            "1,234/2,000"
        );
        let remaining = |count: i32| {
            english(
                "@astryx.textArea.charactersRemaining",
                &[("count", count.into())],
            )
        };
        assert_eq!(remaining(1), "1 character remaining");
        assert_eq!(remaining(0), "0 characters remaining");
        assert_eq!(remaining(1500), "1,500 characters remaining");
        assert_eq!(english("@astryx.unknown", &[]), "@astryx.unknown");
    }

    #[test]
    fn follows_icu_syntax() {
        let n = |n: f64| [("n", MessageArg::Number(n))];
        let plural = "{n, plural, =0 {none} one {# item} other {# items}}";
        assert_eq!(format_english(plural, &n(0.0)), "none");
        assert_eq!(format_english(plural, &n(1.0)), "1 item");
        assert_eq!(format_english(plural, &n(2500.0)), "2,500 items");
        let offset =
            "{n, plural, offset:1 =0 {nobody} one {you and # other} other {you and # others}}";
        assert_eq!(format_english(offset, &n(2.0)), "you and 1 other");
        let ordinal = "{n, selectordinal, one {#st} two {#nd} few {#rd} other {#th}}";
        let ordinals: Vec<_> = [1.0, 2.0, 3.0, 4.0, 11.0, 12.0, 21.0, 113.0]
            .map(|v| format_english(ordinal, &n(v)))
            .into();
        assert_eq!(
            ordinals,
            ["1st", "2nd", "3rd", "4th", "11th", "12th", "21st", "113th"]
        );
        let select = "{who, select, me {You} other {{who}}} moved it";
        assert_eq!(
            format_english(select, &[("who", "me".into())]),
            "You moved it"
        );
        assert_eq!(
            format_english(select, &[("who", "Ann".into())]),
            "Ann moved it"
        );
        assert_eq!(
            format_english("Can't move '{label}' ''here''", &[]),
            "Can't move {label} 'here'"
        );
        assert_eq!(format_english("{n, number}", &n(0.12345)), "0.123");
        assert_eq!(
            format_english("{n, number, ::group-off}", &n(1023.0)),
            "1023"
        );
        let decimal = "{n, number, :: .0 group-off}";
        assert_eq!(format_english(decimal, &n(1023.0)), "1023.0");
        assert_eq!(format_english(decimal, &n(1.46)), "1.5");
        assert_eq!(format_english("{n}", &n(-1_234_567.0)), "-1,234,567");
        assert_eq!(format_english("{n}", &n(999.0)), "999");
        assert_eq!(format_english("Hi {name}", &[]), "Hi {name}");
    }

    /// What `Intl.PluralRules` (Node 20) picks for each of `PLURAL_SAMPLES`
    /// (`z`ero, `o`ne, `t`wo, `f`ew, `m`any, `x` other) and how
    /// `Intl.NumberFormat` writes `NUMBER_SAMPLES`, per Astryx locale.
    const INTL: &[(&str, &str, [&str; 5])] = &[
        (
            "af-ZA",
            "xoxxxxxxxxxxxxxxxxxx",
            [
                "1\u{a0}234",
                "12\u{a0}345",
                "1\u{a0}234\u{a0}567,891",
                "-1\u{a0}234,5",
                "0,5",
            ],
        ),
        (
            "ar-SA",
            "zotffmmmmmxxxmxxxxxx",
            ["١٬٢٣٤", "١٢٬٣٤٥", "١٬٢٣٤٬٥٦٧٫٨٩١", "\u{61c}-١٬٢٣٤٫٥", "٠٫٥"],
        ),
        (
            "ca-ES",
            "xoxxxxxxxxxxxxmmxxxx",
            ["1.234", "12.345", "1.234.567,891", "-1.234,5", "0,5"],
        ),
        (
            "cs-CZ",
            "xoffxxxxxxxxxxxxmmmm",
            [
                "1\u{a0}234",
                "12\u{a0}345",
                "1\u{a0}234\u{a0}567,891",
                "-1\u{a0}234,5",
                "0,5",
            ],
        ),
        (
            "da-DK",
            "xoxxxxxxxxxxxxxxooxo",
            ["1.234", "12.345", "1.234.567,891", "-1.234,5", "0,5"],
        ),
        (
            "de-DE",
            "xoxxxxxxxxxxxxxxxxxx",
            ["1.234", "12.345", "1.234.567,891", "-1.234,5", "0,5"],
        ),
        (
            "el-GR",
            "xoxxxxxxxxxxxxxxxxxx",
            ["1.234", "12.345", "1.234.567,891", "-1.234,5", "0,5"],
        ),
        (
            "es-ES",
            "xoxxxxxxxxxxxxmmxxxx",
            ["1234", "12.345", "1.234.567,891", "-1234,5", "0,5"],
        ),
        (
            "fa-IR",
            "ooxxxxxxxxxxxxxxoxxx",
            [
                "۱٬۲۳۴",
                "۱۲٬۳۴۵",
                "۱٬۲۳۴٬۵۶۷٫۸۹۱",
                "\u{200e}\u{2212}۱٬۲۳۴٫۵",
                "۰٫۵",
            ],
        ),
        (
            "fi-FI",
            "xoxxxxxxxxxxxxxxxxxx",
            [
                "1\u{a0}234",
                "12\u{a0}345",
                "1\u{a0}234\u{a0}567,891",
                "\u{2212}1\u{a0}234,5",
                "0,5",
            ],
        ),
        (
            "fr-FR",
            "ooxxxxxxxxxxxxmmooxo",
            [
                "1\u{202f}234",
                "12\u{202f}345",
                "1\u{202f}234\u{202f}567,891",
                "-1\u{202f}234,5",
                "0,5",
            ],
        ),
        (
            "he-IL",
            "xotxxxxxxxxxxxxxoxxx",
            [
                "1,234",
                "12,345",
                "1,234,567.891",
                "\u{200e}-1,234.5",
                "0.5",
            ],
        ),
        (
            "hu-HU",
            "xoxxxxxxxxxxxxxxxxxx",
            [
                "1234",
                "12\u{a0}345",
                "1\u{a0}234\u{a0}567,891",
                "-1234,5",
                "0,5",
            ],
        ),
        (
            "it-IT",
            "xoxxxxxxxxxxxxmmxxxx",
            ["1234", "12.345", "1.234.567,891", "-1234,5", "0,5"],
        ),
        (
            "ja-JP",
            "xxxxxxxxxxxxxxxxxxxx",
            ["1,234", "12,345", "1,234,567.891", "-1,234.5", "0.5"],
        ),
        (
            "ko-KR",
            "xxxxxxxxxxxxxxxxxxxx",
            ["1,234", "12,345", "1,234,567.891", "-1,234.5", "0.5"],
        ),
        (
            "nl-NL",
            "xoxxxxxxxxxxxxxxxxxx",
            ["1.234", "12.345", "1.234.567,891", "-1.234,5", "0,5"],
        ),
        (
            "no-NO",
            "xoxxxxxxxxxxxxxxxxxx",
            [
                "1\u{a0}234",
                "12\u{a0}345",
                "1\u{a0}234\u{a0}567,891",
                "\u{2212}1\u{a0}234,5",
                "0,5",
            ],
        ),
        (
            "pl-PL",
            "moffmmmmfmmmfmmmxxxx",
            [
                "1234",
                "12\u{a0}345",
                "1\u{a0}234\u{a0}567,891",
                "-1234,5",
                "0,5",
            ],
        ),
        (
            "pt-BR",
            "ooxxxxxxxxxxxxmmooxo",
            ["1.234", "12.345", "1.234.567,891", "-1.234,5", "0,5"],
        ),
        (
            "pt-PT",
            "xoxxxxxxxxxxxxmmxxxx",
            [
                "1234",
                "12\u{a0}345",
                "1\u{a0}234\u{a0}567,891",
                "-1234,5",
                "0,5",
            ],
        ),
        (
            "ro-RO",
            "fofffffxxxxfffxxffff",
            ["1.234", "12.345", "1.234.567,891", "-1.234,5", "0,5"],
        ),
        (
            "ru-RU",
            "moffmmmofmmofmmmxxxx",
            [
                "1\u{a0}234",
                "12\u{a0}345",
                "1\u{a0}234\u{a0}567,891",
                "-1\u{a0}234,5",
                "0,5",
            ],
        ),
        (
            "sr-SP",
            "xoffxxxofxxofxxxxxox",
            ["1.234", "12.345", "1.234.567,891", "-1.234,5", "0,5"],
        ),
        (
            "sv-SE",
            "xoxxxxxxxxxxxxxxxxxx",
            [
                "1\u{a0}234",
                "12\u{a0}345",
                "1\u{a0}234\u{a0}567,891",
                "\u{2212}1\u{a0}234,5",
                "0,5",
            ],
        ),
        (
            "tr-TR",
            "xoxxxxxxxxxxxxxxxxxx",
            ["1.234", "12.345", "1.234.567,891", "-1.234,5", "0,5"],
        ),
        (
            "uk-UA",
            "moffmmmofmmofmmmxxxx",
            [
                "1\u{a0}234",
                "12\u{a0}345",
                "1\u{a0}234\u{a0}567,891",
                "-1\u{a0}234,5",
                "0,5",
            ],
        ),
        (
            "vi-VN",
            "xxxxxxxxxxxxxxxxxxxx",
            ["1.234", "12.345", "1.234.567,891", "-1.234,5", "0,5"],
        ),
        (
            "zh-CN",
            "xxxxxxxxxxxxxxxxxxxx",
            ["1,234", "12,345", "1,234,567.891", "-1,234.5", "0.5"],
        ),
        (
            "zh-TW",
            "xxxxxxxxxxxxxxxxxxxx",
            ["1,234", "12,345", "1,234,567.891", "-1,234.5", "0.5"],
        ),
        (
            "en-US",
            "xoxxxxxxxxxxxxxxxxxx",
            ["1,234", "12,345", "1,234,567.891", "-1,234.5", "0.5"],
        ),
    ];
    const PLURAL_SAMPLES: [f64; 20] = [
        0.0,
        1.0,
        2.0,
        3.0,
        5.0,
        11.0,
        12.0,
        21.0,
        22.0,
        25.0,
        100.0,
        101.0,
        102.0,
        111.0,
        1_000_000.0,
        2_000_000.0,
        0.5,
        1.5,
        2.1,
        1.25,
    ];
    const NUMBER_SAMPLES: [f64; 5] = [1234.0, 12345.0, 1_234_567.891, -1234.5, 0.5];

    #[test]
    fn plurals_and_numbers_follow_intl() {
        for (tag, plurals, numbers) in INTL {
            let rules = rules(tag);
            let picked: String = PLURAL_SAMPLES
                .iter()
                .map(|&n| match (rules.plural)(Operands::of(n)) {
                    "zero" => 'z',
                    "one" => 'o',
                    "two" => 't',
                    "few" => 'f',
                    "many" => 'm',
                    _ => 'x',
                })
                .collect();
            assert_eq!(picked, *plurals, "plural categories in {tag}");
            let written = NUMBER_SAMPLES.map(|n| number(n, &rules));
            assert_eq!(written, *numbers, "numbers in {tag}");
        }
    }

    /// What Node 20's `Intl.ListFormat` (narrow conjunction) gives for `a, b`
    /// and `a, b, c`, per Astryx locale.
    #[test]
    fn lists_follow_intl() {
        const LISTS: &[(&str, &str, &str)] = &[
            (
                "en cs-CZ el-GR fr-FR nl-NL pt-BR pt-PT ro-RO ru-RU sv-SE tr-TR uk-UA vi-VN",
                "a, b",
                "a, b, c",
            ),
            ("af-ZA", "a en b", "a, b, c"),
            ("ar-SA", "a وb", "a وb وc"),
            ("ca-ES pl-PL", "a i b", "a, b i c"),
            ("da-DK no-NO", "a og b", "a, b og c"),
            ("de-DE", "a und b", "a, b und c"),
            ("es-ES", "a y b", "a, b y c"),
            ("fa-IR", "a،\u{200f} b", "a،\u{200f} b،\u{200f} c"),
            ("fi-FI", "a ja b", "a, b ja c"),
            ("he-IL", "a ו-b", "a, b ו-c"),
            ("hu-HU", "a és b", "a, b és c"),
            ("it-IT", "a e b", "a, b e c"),
            ("ja-JP zh-CN", "a、b", "a、b、c"),
            ("ko-KR", "a 및 b", "a, b 및 c"),
            ("sr-SP", "a и b", "a, b и c"),
            ("zh-TW", "a、b", "a、b和c"),
        ];
        let items: [SharedString; 3] = ["a".into(), "b".into(), "c".into()];
        let mut seen = 0;
        for (tags, two, three) in LISTS {
            for tag in tags.split(' ') {
                assert_eq!(join_list(tag, &items[..2]), *two, "{tag}");
                assert_eq!(join_list(tag, &items), *three, "{tag}");
                seen += 1;
            }
        }
        assert_eq!(seen, locales().filter(|tag| *tag != "pseudo").count());
        assert_eq!(join_list("en", &items[..1]), "a");
        assert_eq!(join_list("en", &[]), "");
        let pair = |tag, last: &'static str| join_list(tag, &["a".into(), last.into()]);
        assert_eq!(pair("es", "ira"), "a e ira");
        assert_eq!(pair("es", "hielo"), "a y hielo");
        assert_eq!(pair("he", "ג"), "a וג");
        // The words between follow the items, not what they are written as.
        let marked = join_list_as("es", &["a".into(), "ira".into()], |item| {
            format!("<{item}>").into()
        });
        assert_eq!(marked, "<a> e <ira>");
    }

    /// `formatElapsedDuration` in Node's `Intl` for `ELAPSED_SAMPLES`.
    const ELAPSED: &[(&str, [&str; 5])] = &[
        ("en", ["1h 02m", "21h 00m", "12m 08s", "34s", "1s"]),
        (
            "af-ZA",
            [
                "1 u. 02 min.",
                "21 u. 00 min.",
                "12 min. 08 s.",
                "34 s.",
                "1 s.",
            ],
        ),
        (
            "ar-SA",
            ["١ س و٠٢ د", "٢١ س و٠٠ د", "١٢ د و٠٨ ث", "٣٤ ث", "١ ث"],
        ),
        (
            "ca-ES",
            [
                "1 h i 02 min",
                "21 h i 00 min",
                "12 min i 08 s",
                "34 s",
                "1 s",
            ],
        ),
        (
            "cs-CZ",
            ["1 h 02 m", "21 h 00 m", "12 m 08 s", "34 s", "1 s"],
        ),
        (
            "da-DK",
            ["1 t og 02 m", "21 t og 00 m", "12 m og 08 s", "34 s", "1 s"],
        ),
        (
            "de-DE",
            [
                "1h, 02 Min.",
                "21h, 00 Min.",
                "12 Min., 08 Sek.",
                "34 Sek.",
                "1 Sek.",
            ],
        ),
        (
            "el-GR",
            ["1 ώ 02 λ", "21 ώ 00 λ", "12 λ 08 δ", "34 δ", "1 δ"],
        ),
        ("es-ES", ["1h 02min", "21h 00min", "12min 08s", "34s", "1s"]),
        ("fa-IR", ["۱h ۰۲m", "۲۱h ۰۰m", "۱۲m ۰۸s", "۳۴s", "۱s"]),
        ("fi-FI", ["1t 02min", "21t 00min", "12min 08s", "34s", "1s"]),
        ("fr-FR", ["1h 02min", "21h 00min", "12min 08s", "34s", "1s"]),
        (
            "he-IL",
            [
                "1 שע׳ 02 דק׳",
                "21 שע׳ 00 דק׳",
                "12 דק׳ 08 שנ׳",
                "34 שנ׳",
                "1 שנ׳",
            ],
        ),
        (
            "hu-HU",
            [
                "1 ó és 02 p",
                "21 ó és 00 p",
                "12 p és 08 mp",
                "34 mp",
                "1 mp",
            ],
        ),
        ("it-IT", ["1h 02min", "21h 00min", "12min 08s", "34s", "1s"]),
        ("ja-JP", ["1h02m", "21h00m", "12m08s", "34s", "1s"]),
        (
            "ko-KR",
            ["1시간 02분", "21시간 00분", "12분 08초", "34초", "1초"],
        ),
        (
            "nl-NL",
            ["1 u, 02 m", "21 u, 00 m", "12 m, 08 s", "34 s", "1 s"],
        ),
        ("no-NO", ["1t, 02m", "21t, 00m", "12m, 08s", "34s", "1s"]),
        (
            "pl-PL",
            [
                "1 h i 02 min",
                "21 h i 00 min",
                "12 min i 08 s",
                "34 s",
                "1 s",
            ],
        ),
        (
            "pt-BR",
            ["1 h 02 min", "21 h 00 min", "12 min 08 s", "34 s", "1 s"],
        ),
        (
            "pt-PT",
            [
                "1 h e 02 min",
                "21 h e 00 min",
                "12 min e 08 s",
                "34 s",
                "1 s",
            ],
        ),
        (
            "ro-RO",
            ["1 h, 02 m", "21 h, 00 m", "12 m, 08 s", "34 s", "1 s"],
        ),
        (
            "ru-RU",
            ["1 ч 02 мин", "21 ч 00 мин", "12 мин 08 с", "34 с", "1 с"],
        ),
        (
            "sr-SP",
            ["1 ч и 02 м", "21 ч и 00 м", "12 м и 08 с", "34 с", "1 с"],
        ),
        ("sv-SE", ["1h 02m", "21h 00m", "12m 08s", "34s", "1s"]),
        ("tr-TR", ["1 sa 02d", "21s 00d", "12d 08sn", "34sn", "1sn"]),
        ("uk-UA", ["1г і 02х", "21г і 00х", "12х і 08с", "34с", "1с"]),
        (
            "vi-VN",
            [
                "1 giờ 02 phút",
                "21 giờ 00 phút",
                "12 phút 08 giây",
                "34 giây",
                "1 giây",
            ],
        ),
        (
            "zh-CN",
            ["1小时02分钟", "21小时00分钟", "12分钟08秒", "34秒", "1秒"],
        ),
        (
            "zh-TW",
            [
                "1 小時02 分鐘",
                "21 小時00 分鐘",
                "12 分鐘08 秒",
                "34 秒",
                "1 秒",
            ],
        ),
    ];

    #[test]
    fn elapsed_durations_follow_intl() {
        use DurationUnit::{Hour, Minute, Second};
        let samples: [&[(DurationUnit, u64)]; 5] = [
            &[(Hour, 1), (Minute, 2)],
            &[(Hour, 21), (Minute, 0)],
            &[(Minute, 12), (Second, 8)],
            &[(Second, 34)],
            &[(Second, 1)],
        ];
        for (tag, expected) in ELAPSED {
            let written = samples.map(|parts| elapsed_duration(tag, parts));
            assert_eq!(written, *expected, "elapsed durations in {tag}");
        }
        let tags: Vec<_> = ELAPSED.iter().map(|(tag, _)| *tag).collect();
        for tag in locales().filter(|tag| *tag != "pseudo") {
            assert!(tags.contains(&tag), "no elapsed duration fixture for {tag}");
        }
    }
    #[test]
    fn every_bundled_locale_has_rules() {
        let tags: Vec<_> = INTL.iter().map(|(tag, ..)| *tag).collect();
        for tag in locales().filter(|tag| !["en", "pseudo"].contains(tag)) {
            assert!(tags.contains(&tag), "no Intl fixture for {tag}");
        }
    }

    #[test]
    fn catalogs_are_sorted_for_lookup() {
        let catalogs = crate::tokens::LOCALE_MESSAGES;
        assert!(catalogs.windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!(catalogs.len(), 31);
        for (tag, messages) in catalogs {
            assert!(messages.windows(2).all(|w| w[0].0 < w[1].0), "{tag}");
            for (key, _) in *messages {
                assert!(english_pattern(key).is_some(), "{tag} {key} has no English");
            }
        }
    }

    fn bundled(locale: &str, key: &str, args: &[(&str, MessageArg)]) -> String {
        Message { key, args, locale }.bundled().to_string()
    }

    #[test]
    fn formats_astryx_translations() {
        assert_eq!(bundled("fr-FR", "@astryx.banner.expand", &[]), "Développer");
        let remaining = |locale, count: i32| {
            bundled(
                locale,
                "@astryx.textArea.charactersRemaining",
                &[("count", count.into())],
            )
        };
        assert_eq!(remaining("ru-RU", 21), "осталось 21 символ");
        assert_eq!(remaining("ru-RU", 22), "осталось 22 символа");
        assert_eq!(remaining("ru-RU", 25), "осталось 25 символов");
        assert_eq!(remaining("ru-RU", 1500), "осталось 1\u{a0}500 символов");
        assert_eq!(remaining("ar-SA", 22), "تبقّى ٢٢ حرفًا");
        assert_eq!(remaining("de-DE", 1), "1 Zeichen übrig");
        assert_eq!(bundled("pseudo", "@astryx.banner.expand", &[]), "⟦Éẋþàñð⟧");
        // A message the catalog leaves out is the English, in the locale's
        // numbers.
        assert_eq!(
            bundled(
                "pl-PL",
                "@astryx.textArea.counter",
                &[("count", 1234.into()), ("limit", 20000.into())]
            ),
            "1234/20\u{a0}000"
        );
    }

    #[test]
    fn finds_the_catalog_along_the_locale_chain() {
        let expand = |locale| bundled(locale, "@astryx.banner.expand", &[]);
        assert_eq!(expand("fr-CA"), "Développer");
        assert_eq!(expand("fr"), "Développer");
        assert_eq!(expand("zh_cn"), "展开");
        assert_eq!(expand("pt"), bundled("pt-BR", "@astryx.banner.expand", &[]));
        assert_eq!(
            expand("de-AT-1996"),
            bundled("de-DE", "@astryx.banner.expand", &[])
        );
        assert_eq!(expand("xx-YY"), "Expand");
        assert_eq!(expand("en"), "Expand");
        // A locale without a catalog still counts in its own language.
        assert_eq!(
            bundled(
                "fr-CA",
                "@astryx.textArea.counter",
                &[("count", 1234.into()), ("limit", 2000.into())]
            ),
            "1\u{202f}234/2\u{202f}000"
        );
    }
    #[gpui::test]
    fn the_apps_translator_comes_first(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            assert_eq!(translate(cx, "@astryx.banner.expand", &[]), "Expand");
            set_translator(cx, |message, _| {
                (message.key == "@astryx.banner.expand").then(|| "Développer".into())
            });
            assert_eq!(translate(cx, "@astryx.banner.expand", &[]), "Développer");
            assert_eq!(translate(cx, "@astryx.banner.collapse", &[]), "Collapse");
            assert_eq!(locale(cx), "en");
            set_locale(cx, "fr-FR");
            assert_eq!(locale(cx), "fr-FR");
            assert_eq!(translate(cx, "@astryx.banner.expand", &[]), "Développer");
            assert_eq!(translate(cx, "@astryx.banner.collapse", &[]), "Réduire");
            set_translator(cx, |message, _| {
                (message.key == "@astryx.textArea.counter")
                    .then(|| message.format("{count, number} sur {limit, number}"))
            });
            assert_eq!(
                translate(
                    cx,
                    "@astryx.textArea.counter",
                    &[("count", 1500.into()), ("limit", 2000.into())]
                ),
                "1\u{202f}500 sur 2\u{202f}000"
            );
        });
    }
}
