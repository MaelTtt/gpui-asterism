//! Astryx's NumberInput text rules (`NumberInput/numberParser.ts`,
//! `numberInputCommit.ts`, and the stepping in `NumberInput.tsx`): reading
//! a number the way a person in a locale writes or pastes one, deciding
//! what a draft commits, and stepping on the field's grid.

use crate::i18n;

/// Why a [`NumberInput`](super::NumberInput) rejects the text a person
/// typed, as Astryx's `NumberInputEntryError` reports it.
#[derive(Clone, Debug, PartialEq)]
pub enum NumberInputEntryError {
    /// Text that is not a number.
    Unreadable { text: String },
    /// A number with a fraction in an integer-only field.
    Fractional { text: String, value: f64 },
    /// Any number while `min` is above `max`, so no number fits.
    OutOfRange { text: String, value: f64 },
}

impl NumberInputEntryError {
    /// The typed text.
    pub fn text(&self) -> &str {
        match self {
            Self::Unreadable { text }
            | Self::Fractional { text, .. }
            | Self::OutOfRange { text, .. } => text,
        }
    }

    /// The number the text names, for [`Fractional`](Self::Fractional) and
    /// [`OutOfRange`](Self::OutOfRange).
    pub fn value(&self) -> Option<f64> {
        match self {
            Self::Unreadable { .. } => None,
            Self::Fractional { value, .. } | Self::OutOfRange { value, .. } => Some(*value),
        }
    }

    /// Astryx's `kind`: `unreadable`, `fractional` or `outOfRange`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Unreadable { .. } => "unreadable",
            Self::Fractional { .. } => "fractional",
            Self::OutOfRange { .. } => "outOfRange",
        }
    }
}

/// The rules a draft is judged by.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Rules {
    pub(crate) min: Option<f64>,
    pub(crate) max: Option<f64>,
    pub(crate) integer_only: bool,
    pub(crate) locale: String,
}

/// What committing a draft does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Commit {
    Value { value: f64, clamped: bool },
    Clear,
    Revert,
}

/// The separators and group sizes `locale` writes numbers with, as `Intl`
/// gives them; the group separator folded as NFKC folds it.
struct Symbols {
    group: char,
    decimal: char,
    primary: usize,
    secondary: usize,
}

fn symbols(locale: &str) -> Symbols {
    let (group, decimal) = i18n::number_separators(locale);
    let mut subtags = locale.split(['-', '_']);
    let language = subtags.next().unwrap_or_default().to_ascii_lowercase();
    // Indian grouping (lakh, crore): groups of two left of the last three.
    let lakh = language == "hi" || subtags.any(|s| s.eq_ignore_ascii_case("IN"));
    Symbols {
        group: fold(group),
        decimal,
        primary: 3,
        secondary: if lakh { 2 } else { 3 },
    }
}

/// What NFKC does to the characters a number is written with: full-width
/// forms and mathematical digits become ASCII, and the space family a
/// plain space. Other characters stay.
fn fold(c: char) -> char {
    match c {
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xff01 + 0x21).unwrap_or(c),
        '\u{a0}' | '\u{2000}'..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}' => ' ',
        '\u{1d7ce}'..='\u{1d7ff}' => char::from(b'0' + ((c as u32 - 0x1d7ce) % 10) as u8),
        _ => c,
    }
}

/// Zero-width joiners, bidi marks and isolates, and the byte order mark.
pub(super) fn invisible(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{61c}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

/// The zero of each decimal digit script in the Basic Multilingual Plane
/// and the common supplementary ones; each script's ten digits follow it.
const DIGIT_ZEROS: &[u32] = &[
    0x660, 0x6f0, 0x7c0, 0x966, 0x9e6, 0xa66, 0xae6, 0xb66, 0xbe6, 0xc66, 0xce6, 0xd66, 0xde6,
    0xe50, 0xed0, 0xf20, 0x1040, 0x1090, 0x17e0, 0x1810, 0x1946, 0x19d0, 0x1a80, 0x1a90, 0x1b50,
    0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0, 0xa9f0, 0xaa50, 0xabf0, 0x104a0,
    0x10d30, 0x11066, 0x110f0, 0x11136, 0x111d0, 0x112f0, 0x11450, 0x114d0, 0x11650, 0x116c0,
    0x11730, 0x118e0, 0x11950, 0x11c50, 0x11d50, 0x11da0, 0x16a60, 0x16ac0, 0x16b50, 0x1e140,
    0x1e2f0, 0x1e950, 0x1fbf0,
];

/// `c` as an ASCII digit if it is a decimal digit of any script.
pub(super) fn ascii_digit(c: char) -> Option<char> {
    let code = c as u32;
    if c.is_ascii_digit() {
        return Some(c);
    }
    DIGIT_ZEROS
        .iter()
        .find(|&&zero| (zero..zero + 10).contains(&code))
        .map(|zero| char::from(b'0' + (code - zero) as u8))
}

fn currency(c: char) -> bool {
    matches!(
        c,
        '$' | '\u{a2}'..='\u{a5}'
            | '\u{58f}'
            | '\u{60b}'
            | '\u{7fe}'
            | '\u{7ff}'
            | '\u{9f2}'
            | '\u{9f3}'
            | '\u{9fb}'
            | '\u{af1}'
            | '\u{bf9}'
            | '\u{e3f}'
            | '\u{17db}'
            | '\u{20a0}'..='\u{20c0}'
            | '\u{a838}'
            | '\u{fdfc}'
            | '\u{fe69}'
            | '\u{ffe0}'
            | '\u{ffe1}'
            | '\u{ffe5}'
            | '\u{ffe6}'
            | '\u{11fdd}'..='\u{11fe0}'
            | '\u{1e2ff}'
            | '\u{1ecb0}'
    )
}

fn minus_or_plus(c: char) -> bool {
    matches!(c, '+' | '\u{2212}' | '\u{2012}' | '\u{2013}' | '-')
}

fn strip_currency(text: &str) -> &str {
    let mut out = text.trim();
    if out.chars().next().is_some_and(currency) {
        out = out[out.chars().next().map_or(0, char::len_utf8)..].trim();
    }
    if out.chars().next_back().is_some_and(currency) {
        out = out[..out.len() - out.chars().next_back().map_or(0, char::len_utf8)].trim();
    }
    out
}

/// Every character some locale writes between digits.
const SEPARATORS: &[char] = &[',', '.', '\'', ' ', '\u{2019}', '\u{66b}', '\u{66c}'];

fn all_digits(s: &str) -> bool {
    s.chars().all(|c| c.is_ascii_digit())
}

/// `core` as a plain machine number under one reading, or `None` when it
/// is not well formed under it. `min_groups` is how many group separators
/// the reading needs before it believes in grouping.
fn read_under(
    core: &str,
    group: Option<char>,
    decimal: Option<char>,
    primary: usize,
    secondary: usize,
    min_groups: usize,
) -> Option<String> {
    let (mut int_text, mut frac_text) = (core, None);
    if let Some(decimal) = decimal.filter(|&d| core.contains(d)) {
        let at = core.find(decimal)?;
        let after = &core[at + decimal.len_utf8()..];
        if after.contains(decimal) {
            return None;
        }
        int_text = &core[..at];
        if !all_digits(after) {
            return None;
        }
        frac_text = Some(after);
    }
    let digits = match group.filter(|&g| int_text.contains(g)) {
        Some(group) => {
            let chunks: Vec<&str> = int_text.split(group).collect();
            if chunks.len() - 1 < min_groups
                || !chunks.iter().all(|c| !c.is_empty() && all_digits(c))
            {
                return None;
            }
            let (first, last) = (chunks[0], chunks[chunks.len() - 1]);
            if last.len() != primary || first.len() > secondary {
                return None;
            }
            if chunks[1..chunks.len() - 1]
                .iter()
                .any(|c| c.len() != secondary)
            {
                return None;
            }
            chunks.concat()
        }
        None => {
            if !all_digits(int_text) {
                return None;
            }
            int_text.to_owned()
        }
    };
    if digits.is_empty() && frac_text.is_none_or(str::is_empty) {
        return None;
    }
    Some(match frac_text {
        Some(frac) => format!("{digits}.{frac}"),
        None => digits,
    })
}

/// No grouping and at most one full stop: what `Number()` reads.
fn machine_number(core: &str) -> bool {
    match core.split_once('.') {
        None => !core.is_empty() && all_digits(core),
        Some((int, frac)) => {
            all_digits(int) && all_digits(frac) && (!int.is_empty() || !frac.is_empty())
        }
    }
}

fn to_plain_number(core: &str, locale: &str) -> Option<String> {
    if !core
        .chars()
        .all(|c| c.is_ascii_digit() || SEPARATORS.contains(&c))
    {
        return None;
    }
    let s = symbols(locale);
    if let Some(read) = read_under(
        core,
        Some(s.group),
        Some(s.decimal),
        s.primary,
        s.secondary,
        1,
    ) {
        return Some(read);
    }
    if machine_number(core) {
        return Some(core.to_owned());
    }
    // A separator repeated with three digits after each occurrence can only
    // be grouping, in every locale.
    let mut separators: Vec<char> = Vec::new();
    for c in core.chars().filter(|c| !c.is_ascii_digit()) {
        if !separators.contains(&c) {
            separators.push(c);
        }
    }
    if separators.is_empty() || separators.len() > 2 {
        return None;
    }
    for &candidate in &separators {
        let occurrences = core.matches(candidate).count();
        let min_groups = if matches!(candidate, ' ' | '\'' | '\u{2019}') {
            1
        } else {
            2
        };
        if occurrences < min_groups {
            continue;
        }
        let other = separators.iter().copied().find(|&s| s != candidate);
        if other.is_some_and(|o| core.matches(o).count() != 1) {
            continue;
        }
        if let Some(read) = read_under(core, Some(candidate), other, 3, 3, min_groups) {
            return Some(read);
        }
    }
    None
}

/// Splits a trailing exponent (`e3`, `E-2`) off `text`.
fn split_exponent(text: &str) -> (&str, i32) {
    let trimmed = text.trim_end();
    let digits_start = trimmed
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_ascii_digit())
        .last()
        .map(|(i, _)| i);
    let Some(start) = digits_start else {
        return (text, 0);
    };
    let mut head = &trimmed[..start];
    let mut negative = false;
    if let Some(rest) = head.strip_suffix(['+', '-']) {
        negative = head.ends_with('-');
        head = rest;
    }
    let head = head.trim_end();
    let Some(mantissa) = head.strip_suffix(['e', 'E']) else {
        return (text, 0);
    };
    let Ok(exponent) = trimmed[start..].parse::<i32>() else {
        return (text, 0);
    };
    (
        mantissa.trim_end(),
        if negative { -exponent } else { exponent },
    )
}

/// A number read out of `text` the way a person in `locale` writes one:
/// their separators and group sizes, any digit script, a currency symbol,
/// a sign at either end, accounting parentheses and an exponent. `None`
/// rather than a guess.
pub(crate) fn parse_locale_number(text: &str, locale: &str) -> Option<f64> {
    let mut normalized = String::with_capacity(text.len());
    for c in text.chars().filter(|&c| !invisible(c)).map(fold) {
        normalized.push(ascii_digit(c).unwrap_or(c));
    }
    let mut rest = normalized.trim();
    let mut sign = 1.0;
    let accounting = rest.len() >= 2 && rest.starts_with('(') && rest.ends_with(')');
    if accounting {
        sign = -1.0;
        rest = rest[1..rest.len() - 1].trim();
    }
    rest = strip_currency(rest);
    let mut written_sign = false;
    if let Some(c) = rest.chars().next().filter(|&c| minus_or_plus(c)) {
        written_sign = true;
        if c != '+' {
            sign = -sign;
        }
        rest = rest[c.len_utf8()..].trim_start();
    } else if let Some(c) = rest.chars().next_back().filter(|&c| minus_or_plus(c)) {
        written_sign = true;
        if c != '+' {
            sign = -sign;
        }
        rest = rest[..rest.len() - c.len_utf8()].trim_end();
    }
    if accounting && written_sign {
        return None;
    }
    rest = strip_currency(rest);
    let (rest, exponent) = split_exponent(rest);
    let core = rest.trim();
    if core.is_empty() {
        return None;
    }
    let plain = to_plain_number(core, locale)?;
    let magnitude: f64 = plain.parse().ok()?;
    if !magnitude.is_finite() {
        return None;
    }
    let scaled = if exponent == 0 {
        magnitude
    } else {
        // 15 significant digits, as `toPrecision(15)`: 1.23e3 is 1230.
        format!("{:.14e}", magnitude * 10f64.powi(exponent))
            .parse()
            .ok()?
    };
    if !scaled.is_finite() {
        return None;
    }
    let result = sign * scaled;
    Some(if result == 0.0 { 0.0 } else { result })
}

/// `value` as JavaScript's `String(number)` writes it.
pub(crate) fn js_number(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    let abs = value.abs();
    if abs >= 1e21 || abs < 1e-6 {
        let text = format!("{value:e}");
        match text.split_once('e') {
            Some((mantissa, exponent)) if !exponent.starts_with('-') => {
                format!("{mantissa}e+{exponent}")
            }
            _ => text,
        }
    } else {
        format!("{value}")
    }
}

/// The text shown while the field is focused: the plain number with the
/// locale's decimal separator.
pub(crate) fn format_editable(value: f64, locale: &str) -> String {
    let decimal = symbols(locale).decimal;
    let raw = js_number(value);
    if decimal == '.' {
        raw
    } else {
        raw.replacen('.', decimal.encode_utf8(&mut [0; 4]), 1)
    }
}

fn parse_numeric(input: &str, rules: &Rules) -> Option<f64> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let value = parse_locale_number(trimmed, &rules.locale)?;
    (value.is_finite() && !(rules.integer_only && value.fract() != 0.0)).then_some(value)
}

/// A draft's value when it is a whole number within the range.
pub(crate) fn parse_number_input(input: &str, rules: &Rules) -> Option<f64> {
    let value = parse_numeric(input, rules)?;
    let below = rules.min.is_some_and(|min| value < min);
    let above = rules.max.is_some_and(|max| value > max);
    (!below && !above).then_some(value)
}

/// The range a commit clamps to, integer-only bounds rounded inward.
fn commit_range(rules: &Rules) -> (Option<f64>, Option<f64>) {
    let round = |bound: Option<f64>, f: fn(f64) -> f64| {
        bound.map(|b| if rules.integer_only { f(b) } else { b })
    };
    (round(rules.min, f64::ceil), round(rules.max, f64::floor))
}

/// Why `input` cannot commit, or `None` when it can (empty included). A
/// number outside an ordinary range clamps, so it is no rejection.
pub(crate) fn rejection(input: &str, rules: &Rules) -> Option<NumberInputEntryError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let text = input.to_owned();
    let Some(value) = parse_locale_number(trimmed, &rules.locale).filter(|v| v.is_finite()) else {
        return Some(NumberInputEntryError::Unreadable { text });
    };
    if rules.integer_only && value.fract() != 0.0 {
        return Some(NumberInputEntryError::Fractional { text, value });
    }
    match commit_range(rules) {
        (Some(min), Some(max)) if min > max => {
            Some(NumberInputEntryError::OutOfRange { text, value })
        }
        _ => None,
    }
}

/// What committing `input` does.
pub(crate) fn resolve_commit(input: &str, rules: &Rules, has_clear: bool) -> Commit {
    if input.trim().is_empty() {
        return if has_clear {
            Commit::Clear
        } else {
            Commit::Revert
        };
    }
    let Some(value) = parse_numeric(input, rules) else {
        return Commit::Revert;
    };
    let (min, max) = commit_range(rules);
    if let (Some(min), Some(max)) = (min, max)
        && min > max
    {
        return Commit::Revert;
    }
    let committed = match (min, max) {
        (Some(min), _) if value < min => min,
        (_, Some(max)) if value > max => max,
        _ => value,
    };
    Commit::Value {
        value: committed,
        clamped: committed != value,
    }
}

fn decimal_places(value: f64) -> i32 {
    let text = js_number(value).to_lowercase();
    let (coefficient, exponent) = match text.split_once('e') {
        Some((c, e)) => (c.to_owned(), e.trim_start_matches('+').parse().unwrap_or(0)),
        None => (text, 0),
    };
    let fraction = coefficient
        .split_once('.')
        .map_or(0, |(_, f)| f.len() as i32);
    (fraction - exponent).max(0)
}

fn effective_step(step: Option<f64>, integer_only: bool) -> f64 {
    match step {
        Some(step) if step.is_finite() && step > 0.0 && !(integer_only && step.fract() != 0.0) => {
            step
        }
        _ => 1.0,
    }
}

/// The value one step from `current` in `direction` (`1` or `-1`) on the
/// grid from `min` (or zero) by `step`, clamped to the range; `current`
/// when no step fits.
pub(crate) fn stepped(
    current: Option<f64>,
    direction: i8,
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
    integer_only: bool,
) -> Option<f64> {
    let step = effective_step(step, integer_only);
    let base = min
        .filter(|m| !integer_only || m.fract() == 0.0)
        .unwrap_or(0.0);
    let mut next = match current {
        None => {
            let start = if direction > 0 {
                min.unwrap_or(0.0)
            } else {
                max.unwrap_or(0.0)
            };
            match (integer_only, direction > 0) {
                (true, true) => start.ceil(),
                (true, false) => start.floor(),
                _ => start,
            }
        }
        Some(current) => {
            let position = (current - base) / step;
            let tolerance = f64::EPSILON * position.abs().max(1.0) * 4.0;
            let next_position = if direction > 0 {
                (position + tolerance).floor() + 1.0
            } else {
                (position - tolerance).ceil() - 1.0
            };
            base + next_position * step
        }
    };
    let precision = decimal_places(step).max(decimal_places(base)).min(12) as usize;
    next = format!("{next:.precision$}").parse().unwrap_or(next);
    // Clamped after rounding, so a finer bound is never rounded out of range.
    if let Some(min) = min {
        next = next.max(min);
    }
    if let Some(max) = max {
        next = next.min(max);
    }
    if !next.is_finite() || (integer_only && next.fract() != 0.0) {
        return current;
    }
    Some(if next == 0.0 { 0.0 } else { next })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(min: Option<f64>, max: Option<f64>, integer_only: bool) -> Rules {
        Rules {
            min,
            max,
            integer_only,
            locale: "en".into(),
        }
    }

    // The examples in Astryx's numberParser.ts docs.
    #[test]
    fn numbers_read_as_the_locale_writes_them() {
        let read = parse_locale_number;
        assert_eq!(read("1,234,234,234", "en-US"), Some(1_234_234_234.0));
        assert_eq!(read("1,234,234,234", "de-DE"), Some(1_234_234_234.0));
        assert_eq!(read("1,5", "de-DE"), Some(1.5));
        assert_eq!(read("1.5", "de-DE"), Some(1.5));
        assert_eq!(read("1,5", "en-US"), None);
        assert_eq!(read("123-456-789", "en-US"), None);
        assert_eq!(read("1.234", "de-DE"), Some(1234.0));
        assert_eq!(read("1.2345", "de-DE"), Some(1.2345));
        assert_eq!(read("1234.567", "de-DE"), Some(1234.567));
        assert_eq!(read("1 234", "en-US"), Some(1234.0));
        assert_eq!(read("1\u{a0}234,5", "fr-FR"), Some(1234.5));
        assert_eq!(read("1,23,456", "en-IN"), Some(123_456.0));
    }

    #[test]
    fn spreadsheet_shapes_read_back() {
        let read = |text| parse_locale_number(text, "en");
        assert_eq!(read("(1,234)"), Some(-1234.0));
        assert_eq!(read("(-1,234)"), None);
        assert_eq!(read("$1,234.50"), Some(1234.5));
        assert_eq!(read("\u{2212}5"), Some(-5.0));
        assert_eq!(read("5-"), Some(-5.0));
        assert_eq!(read("1.23e3"), Some(1230.0));
        assert_eq!(read("2E-2"), Some(0.02));
        assert_eq!(read("\u{ff11}\u{ff12}"), Some(12.0));
        assert_eq!(read("\u{661}\u{662}"), Some(12.0));
        assert_eq!(read("\u{200e}42\u{200f}"), Some(42.0));
        assert_eq!(read(".5"), Some(0.5));
        assert_eq!(read("-0"), Some(0.0));
        assert_eq!(read("abc"), None);
        assert_eq!(read(""), None);
        assert_eq!(read("1.2.3"), None);
    }

    #[test]
    fn numbers_print_as_javascript_prints_them() {
        assert_eq!(js_number(5.0), "5");
        assert_eq!(js_number(0.1), "0.1");
        assert_eq!(js_number(-2.5), "-2.5");
        assert_eq!(js_number(1e21), "1e+21");
        assert_eq!(js_number(1.5e-7), "1.5e-7");
        assert_eq!(format_editable(1.5, "de"), "1,5");
    }

    #[test]
    fn a_draft_commits_clears_or_reverts() {
        let r = rules(Some(1.0), Some(10.0), true);
        assert_eq!(
            resolve_commit("4", &r, false),
            Commit::Value {
                value: 4.0,
                clamped: false
            }
        );
        assert_eq!(
            resolve_commit("40", &r, false),
            Commit::Value {
                value: 10.0,
                clamped: true
            }
        );
        assert_eq!(resolve_commit(" ", &r, false), Commit::Revert);
        assert_eq!(resolve_commit("", &r, true), Commit::Clear);
        assert_eq!(resolve_commit("2.5", &r, false), Commit::Revert);
        assert_eq!(parse_number_input("40", &r), None);
        assert_eq!(parse_number_input("7", &r), Some(7.0));
    }

    #[test]
    fn rejections_name_why() {
        let r = rules(None, None, true);
        assert_eq!(
            rejection("abc", &r),
            Some(NumberInputEntryError::Unreadable { text: "abc".into() })
        );
        assert_eq!(rejection("2.5", &r).map(|e| e.kind()), Some("fractional"));
        assert_eq!(rejection("", &r), None);
        assert_eq!(rejection("99", &rules(Some(1.0), Some(10.0), false)), None);
        assert_eq!(
            rejection("3", &rules(Some(5.0), Some(2.0), false)).map(|e| e.kind()),
            Some("outOfRange")
        );
        // Integer bounds round inward: no whole number lies in [1.2, 1.8].
        assert_eq!(
            rejection("1", &rules(Some(1.2), Some(1.8), true)).map(|e| e.kind()),
            Some("outOfRange")
        );
    }

    #[test]
    fn steps_land_on_the_grid_and_stop_at_the_bounds() {
        assert_eq!(
            stepped(Some(5.0), 1, Some(1.0), Some(10.0), None, false),
            Some(6.0)
        );
        assert_eq!(
            stepped(Some(10.0), 1, None, Some(10.0), None, false),
            Some(10.0)
        );
        assert_eq!(stepped(None, 1, Some(3.0), None, None, false), Some(3.0));
        assert_eq!(stepped(None, -1, None, Some(8.5), None, true), Some(8.0));
        assert_eq!(
            stepped(Some(0.1), 1, None, None, Some(0.2), false),
            Some(0.2)
        );
        assert_eq!(
            stepped(Some(0.3), -1, None, None, Some(0.1), false),
            Some(0.2)
        );
        assert_eq!(
            stepped(Some(2.0), 1, Some(0.5), None, Some(1.0), false),
            Some(2.5)
        );
        assert_eq!(stepped(Some(-1.0), 1, None, None, None, false), Some(0.0));
        assert_eq!(effective_step(Some(0.5), true), 1.0);
    }
}
