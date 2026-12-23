//! Astryx's typed-date rules (`utils/calendarDateParser.ts`,
//! `utils/dateParser.ts` and the reading in `DateInput/useTypedDate.ts`):
//! what the text in a date field says, in the way its locale writes a
//! Gregorian date.
//!
//! The words come from the locale's [`DateLexicon`]. Text that Astryx hands
//! to the browser's `Date` as a last resort is unreadable here.

use std::sync::LazyLock;

use asterism_tokens::{DateField, DateLexicon, DateWord, DateWordMeaning};
use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use jiff::civil::Date;
use regex::Regex;

use super::number_parse::{ascii_digit, invisible};
use crate::datetime;

/// Why a [`DateInput`](super::DateInput) rejects the text a person typed,
/// as Astryx's `DateInputEntryError` reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DateInputEntryError {
    /// Text that is not a date.
    Unreadable { text: String },
    /// Part of a date, which Enter or blur cannot finish.
    Incomplete { text: String },
    /// A date the calendar does not have, such as 30 February.
    Nonexistent { text: String },
    /// A date before `min` or after `max`.
    OutOfRange { text: String, date: Date },
    /// A date that a date constraint rules out.
    Unavailable { text: String, date: Date },
}

impl DateInputEntryError {
    /// The typed text.
    pub fn text(&self) -> &str {
        match self {
            Self::Unreadable { text }
            | Self::Incomplete { text }
            | Self::Nonexistent { text }
            | Self::OutOfRange { text, .. }
            | Self::Unavailable { text, .. } => text,
        }
    }

    /// The date the text names, for [`OutOfRange`](Self::OutOfRange) and
    /// [`Unavailable`](Self::Unavailable).
    pub fn date(&self) -> Option<Date> {
        match self {
            Self::OutOfRange { date, .. } | Self::Unavailable { date, .. } => Some(*date),
            _ => None,
        }
    }

    /// Astryx's `kind`: `unreadable`, `incomplete`, `nonexistent`,
    /// `outOfRange` or `unavailable`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Unreadable { .. } => "unreadable",
            Self::Incomplete { .. } => "incomplete",
            Self::Nonexistent { .. } => "nonexistent",
            Self::OutOfRange { .. } => "outOfRange",
            Self::Unavailable { .. } => "unavailable",
        }
    }
}

/// How a typed text reads (Astryx's `CalendarDateParseResult`). `complete`
/// is true when more typing cannot change what it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reading {
    Empty,
    /// Part of a date.
    Incomplete,
    Unreadable,
    Nonexistent {
        complete: bool,
    },
    /// A date that cannot be picked.
    Refused {
        date: Date,
        complete: bool,
    },
    Value {
        date: Date,
        complete: bool,
    },
}

/// What a typed text is read against.
pub(super) struct Rules<'a> {
    pub(super) locale: &'a str,
    pub(super) today: Date,
    pub(super) allows: &'a dyn Fn(Date) -> bool,
}

/// Reads `text` as a date field does.
pub(super) fn read(text: &str, rules: &Rules<'_>) -> Reading {
    let lexicon = datetime::typed_lexicon(rules.locale);
    let reading = read_in_locale(text, lexicon, rules);
    if !matches!(reading, Reading::Unreadable | Reading::Nonexistent { .. }) {
        return reading;
    }
    // A form only the general parser reads, such as a day first where the
    // month is. It is never complete, so it commits on Enter or blur alone.
    match read_anywhere(text, lexicon, rules.today) {
        Some(date) => finish(Some(date), false, rules),
        None => reading,
    }
}

fn finish(date: Option<Date>, complete: bool, rules: &Rules<'_>) -> Reading {
    match date {
        None => Reading::Nonexistent { complete },
        Some(date) if !(rules.allows)(date) => Reading::Refused { date, complete },
        Some(date) => Reading::Value { date, complete },
    }
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a valid pattern")
}

static LETTER: LazyLock<Regex> = LazyLock::new(|| regex(r"^[\p{L}\p{M}]"));
static SEPARATOR: LazyLock<Regex> = LazyLock::new(|| regex(r"^[\p{P}\p{S}]"));
/// A letter of a script written without spaces between words.
static SPACELESS: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"^[\p{Han}\p{Hiragana}\p{Katakana}\p{Hangul}\p{Thai}\p{Lao}\p{Khmer}\p{Myanmar}]")
});
static LATIN_MARKS: LazyLock<Regex> = LazyLock::new(|| regex(r"(\p{Latin})\p{Mn}+"));

/// Whether `class`, anchored to one character, matches `c`.
fn is(class: &Regex, c: Option<char>) -> bool {
    c.is_some_and(|c| class.is_match(c.encode_utf8(&mut [0; 4])))
}

/// `text` in one comparable form: ASCII digits, lower case, no accents on
/// Latin letters. In other scripts a mark is part of the letter.
fn normalize(text: &str, locale: &str) -> String {
    let folded: String = ComposingNormalizerBorrowed::new_nfkc()
        .normalize(text)
        .chars()
        .filter(|&c| !invisible(c) && !matches!(c, '\u{202a}'..='\u{202e}'))
        .map(|c| match c {
            '\u{5f3}' | '\u{2018}' | '\u{2019}' | '\u{2bb}' | '\u{2bc}' | '\u{2bf}' | '`' => '\'',
            '\u{5f4}' | '\u{201c}' | '\u{201d}' => '"',
            _ => ascii_digit(c).unwrap_or(c),
        })
        .collect();
    let language = locale.split(['-', '_']).next().unwrap_or_default();
    let lower = if matches!(language, "tr" | "az") {
        folded.replace('I', "ı").replace('İ', "i").to_lowercase()
    } else {
        folded.to_lowercase()
    };
    if !lower
        .chars()
        .any(|c| matches!(c, '\u{c0}'..='\u{24f}' | '\u{1e00}'..='\u{1eff}'))
    {
        return lower;
    }
    let apart = DecomposingNormalizerBorrowed::new_nfd().normalize(&lower);
    let bare = LATIN_MARKS.replace_all(&apart, "$1");
    ComposingNormalizerBorrowed::new_nfc()
        .normalize(&bare)
        .into_owned()
}

/// A run of digits, whose length matters as much as its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Number<'a>(&'a str);

impl Number<'_> {
    fn value(self) -> u32 {
        self.0.parse().unwrap_or(u32::MAX)
    }

    fn digits(self) -> usize {
        self.0.len()
    }

    /// The number as a month's code holds it, in two digits.
    fn month(self) -> u32 {
        self.0.get(..2).unwrap_or(self.0).parse().unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Token<'a> {
    Number(Number<'a>),
    Month {
        month: u8,
        weekday: bool,
    },
    /// A number written as a month, as in "3月".
    MonthNumber(Number<'a>),
    Era {
        common: bool,
        weekday: bool,
    },
    Word {
        year_marker: bool,
    },
    /// Punctuation, from `start` to `end`.
    Separator {
        start: usize,
        end: usize,
    },
}

impl Token<'_> {
    fn is_month(self) -> bool {
        matches!(self, Self::Month { .. } | Self::MonthNumber(_))
    }

    fn is_era(self) -> bool {
        matches!(self, Self::Era { .. })
    }

    fn is_weekday(self) -> bool {
        matches!(
            self,
            Self::Month { weekday: true, .. } | Self::Era { weekday: true, .. }
        )
    }
}

impl From<&DateWord> for Token<'_> {
    fn from(word: &DateWord) -> Self {
        let weekday = word.weekday;
        match word.meaning {
            DateWordMeaning::Month(month) => Self::Month { month, weekday },
            DateWordMeaning::CommonEra => Self::Era {
                common: true,
                weekday,
            },
            DateWordMeaning::BeforeCommonEra => Self::Era {
                common: false,
                weekday,
            },
            DateWordMeaning::YearMarker => Self::Word { year_marker: true },
            DateWordMeaning::Filler => Self::Word { year_marker: false },
        }
    }
}

fn first(text: &str) -> Option<char> {
    text.chars().next()
}

/// How many bytes of `text` its leading characters that satisfy `test` take.
fn run(text: &str, test: impl Fn(char) -> bool) -> usize {
    text.find(|c| !test(c)).unwrap_or(text.len())
}

/// The text of a separator, without its spaces.
fn punctuation(text: &str) -> String {
    text.split_whitespace().collect()
}

/// Finds a lexicon's words in a typed text.
struct Reader(&'static DateLexicon);

impl Reader {
    /// The longest word `rest` starts with that ends where a word may end.
    fn word(&self, rest: &str) -> Option<&'static DateWord> {
        self.0.words.iter().find(|word| {
            rest.strip_prefix(word.text).is_some_and(|after| {
                let next = first(after);
                let last = word.text.chars().next_back();
                !is(&LETTER, next)
                    || is(&SPACELESS, next)
                    || is(&SPACELESS, last)
                    || !is(&LETTER, last)
            })
        })
    }

    /// A word that runs into the next one with no space.
    fn joined_word(&self, rest: &str) -> Option<&'static DateWord> {
        self.0.words.iter().find(|word| {
            rest.strip_prefix(word.text)
                .is_some_and(|after| self.0.words.iter().any(|w| after.starts_with(w.text)))
        })
    }

    /// The month an abbreviation names when it starts only that one's names.
    fn month_starting(&self, start: &str) -> Option<u8> {
        if start.chars().count() < 3 {
            return None;
        }
        let mut months = self
            .0
            .words
            .iter()
            .filter(|word| word.text.starts_with(start))
            .filter_map(|word| match word.meaning {
                DateWordMeaning::Month(month) => Some(month),
                _ => None,
            });
        let month = months.next()?;
        months.all(|other| other == month).then_some(month)
    }

    /// A month's number with the text that marks it as one, and its length.
    fn month_number<'a>(&self, rest: &'a str) -> Option<(Token<'a>, usize)> {
        self.0.month_templates.iter().find_map(|(before, after)| {
            let number = rest.strip_prefix(before)?;
            let digits = run(number, |c| c.is_ascii_digit());
            if digits == 0 || !number[digits..].starts_with(after) {
                return None;
            }
            Some((
                Token::MonthNumber(Number(&number[..digits])),
                before.len() + digits + after.len(),
            ))
        })
    }

    /// The tokens of `text`, or how it fails to read. `digit_words` reads
    /// the words that start with a digit.
    fn tokens<'a>(&self, text: &'a str, digit_words: bool) -> Result<Vec<Token<'a>>, Reading> {
        let mut tokens = Vec::new();
        let mut digit_word = false;
        let mut at = 0;
        while let Some(c) = first(&text[at..]) {
            let rest = &text[at..];
            if c.is_whitespace() {
                at += c.len_utf8();
            } else if let Some((token, length)) = self.month_number(rest) {
                tokens.push(token);
                at += length;
            } else if c.is_ascii_digit() {
                if let Some(word) = self.word(rest).filter(|_| digit_words) {
                    tokens.push(word.into());
                    digit_word = true;
                    at += word.text.len();
                } else {
                    let digits = run(rest, |c| c.is_ascii_digit());
                    tokens.push(Token::Number(Number(&rest[..digits])));
                    at += digits;
                }
            } else if let Some(word) = self.word(rest) {
                tokens.push(word.into());
                at += word.text.len();
            } else if is(&SEPARATOR, Some(c)) {
                let end = at + run(rest, |c| c.is_whitespace() || is(&SEPARATOR, Some(c)));
                tokens.push(Token::Separator { start: at, end });
                at = end;
            } else {
                let letters = &rest[..run(rest, |c| is(&LETTER, Some(c)))];
                if let Some(word) = self.joined_word(rest) {
                    tokens.push(word.into());
                    at += word.text.len();
                } else if let Some(month) = self.month_starting(letters) {
                    tokens.push(Token::Month {
                        month,
                        weekday: false,
                    });
                    at += letters.len();
                } else if !letters.is_empty()
                    && letters.len() == rest.len()
                    && self.0.words.iter().any(|w| w.text.starts_with(letters))
                {
                    return Err(Reading::Incomplete);
                } else {
                    return Err(Reading::Unreadable);
                }
            }
        }
        // A word such as "1. adars" is a month, and also day 1 of "adars":
        // the day when no other number can be it. A number before a year's
        // word is the year.
        let can_be_day = |(k, token): (usize, &Token<'_>)| {
            let next = tokens[k + 1..]
                .iter()
                .find(|token| !matches!(token, Token::Separator { .. }));
            matches!(token, Token::Number(number) if number.value() <= 31)
                && next != Some(&Token::Word { year_marker: true })
        };
        if digit_word && !tokens.iter().enumerate().any(can_be_day) {
            return self.tokens(text, false);
        }
        Ok(tokens)
    }

    /// Whether the numbers share one separator, or mix the locale's own.
    fn same_separators(&self, text: &str, tokens: &[Token<'_>]) -> bool {
        let own = |separator: &str| self.0.separators.contains(&separator);
        let mut previous: Option<String> = None;
        let mut pending = String::new();
        let mut after_number = false;
        for token in tokens {
            match token {
                Token::Number(_) => {
                    if after_number {
                        let separator = std::mem::take(&mut pending);
                        if previous.as_ref().is_some_and(|previous| {
                            *previous != separator && !(own(&separator) && own(previous))
                        }) {
                            return false;
                        }
                        previous = Some(separator);
                    }
                    after_number = true;
                    pending.clear();
                }
                Token::Separator { start, end } => pending = punctuation(&text[*start..*end]),
                _ => {
                    pending.clear();
                    after_number = false;
                    previous = None;
                }
            }
        }
        true
    }
}

/// A weekday's word can also be a month's or an era's, such as French "mar.".
/// Beside another month or era, the first such word is the weekday.
fn weekdays_as_words(tokens: &mut [Token<'_>]) {
    for eras in [false, true] {
        let named = |token: &Token<'_>| {
            if eras {
                token.is_era()
            } else {
                token.is_month()
            }
        };
        if tokens.iter().filter(|token| named(token)).count() > 1
            && let Some(token) = tokens
                .iter_mut()
                .find(|token| named(token) && token.is_weekday())
        {
            *token = Token::Word { year_marker: false };
        }
    }
}

/// The century that puts a two-digit year at most 80 years before the
/// current one and 19 after.
fn windowed_year(two_digits: u32, current: i16) -> i64 {
    let current = i64::from(current);
    let year = current - current % 100 + i64::from(two_digits);
    if year > current + 19 {
        year - 100
    } else if year < current - 80 {
        year + 100
    } else {
        year
    }
}

fn date(year: i64, month: u32, day: u32) -> Option<Date> {
    if !(1..=9999).contains(&year) {
        return None;
    }
    Date::new(
        i16::try_from(year).ok()?,
        i8::try_from(month).ok()?,
        i8::try_from(day).ok()?,
    )
    .ok()
}

/// Astryx's `parseCalendarDate`, in the Gregorian calendar.
fn read_in_locale(text: &str, lexicon: &'static DateLexicon, rules: &Rules<'_>) -> Reading {
    let normal = normalize(text, rules.locale);
    let text = normal.trim();
    if text.is_empty() {
        return Reading::Empty;
    }
    let reader = Reader(lexicon);
    let mut tokens = match reader.tokens(text, true) {
        Ok(tokens) => tokens,
        Err(reading) => return reading,
    };
    weekdays_as_words(&mut tokens);

    let numbers: Vec<Number<'_>> = tokens
        .iter()
        .filter_map(|token| match token {
            Token::Number(number) => Some(*number),
            _ => None,
        })
        .collect();
    let mut months = tokens.iter().copied().filter(|token| token.is_month());
    let mut eras = tokens.iter().filter_map(|token| match token {
        Token::Era { common, .. } => Some(*common),
        _ => None,
    });
    let (month_token, era) = (months.next(), eras.next());
    if months.next().is_some() || eras.any(|other| Some(other) != era) {
        return Reading::Unreadable;
    }
    if numbers.is_empty() && month_token.is_none() {
        return if era.is_some() {
            Reading::Incomplete
        } else {
            Reading::Unreadable
        };
    }

    // The field each number is, in the order they were typed.
    let fields: Vec<DateField> = if month_token.is_some() {
        let long: Vec<bool> = numbers.iter().map(|n| n.digits() >= 3).collect();
        match long.as_slice() {
            [] => return Reading::Incomplete,
            [true] => vec![DateField::Year],
            [false] => vec![DateField::Day],
            // With a month's name, a number of three or more digits is the
            // year.
            [true, false] => vec![DateField::Year, DateField::Day],
            [false, true] => vec![DateField::Day, DateField::Year],
            [_, _] => lexicon
                .name_order
                .into_iter()
                .filter(|field| *field != DateField::Month)
                .collect(),
            _ => return Reading::Unreadable,
        }
    } else {
        if numbers.len() < 2 {
            return Reading::Incomplete;
        }
        if numbers.len() > 3 || !reader.same_separators(text, &tokens) {
            return Reading::Unreadable;
        }
        if numbers.len() == 2 {
            if numbers.iter().any(|n| n.digits() >= 3) {
                return Reading::Incomplete;
            }
            lexicon
                .order
                .into_iter()
                .filter(|field| *field != DateField::Year)
                .collect()
        } else if lexicon.order[0] != DateField::Year && numbers[0].digits() >= 3 {
            // A leading long number is the year, as ISO dates have it.
            vec![DateField::Year, DateField::Month, DateField::Day]
        } else {
            lexicon.order.to_vec()
        }
    };
    let number = |field| {
        fields
            .iter()
            .position(|other| *other == field)
            .and_then(|k| numbers.get(k).copied())
    };
    let Some(day) = number(DateField::Day) else {
        return Reading::Incomplete;
    };
    let month_number = number(DateField::Month);
    let month = match month_token {
        Some(Token::Month { month, .. }) => u32::from(month),
        Some(Token::MonthNumber(number)) => number.month(),
        _ => month_number.map_or(0, Number::month),
    };
    if !(1..=31).contains(&day.value()) || !(1..=13).contains(&month) {
        // A lone 0 starts a day or a month such as 07.
        let started = [Some(day), month_number].contains(&Some(Number("0")));
        return if started {
            Reading::Incomplete
        } else {
            Reading::Unreadable
        };
    }

    let year_number = number(DateField::Year);
    let (year, year_complete) = match (year_number, era) {
        (None, _) => (i64::from(rules.today.year()), false),
        (Some(year), Some(true)) => (i64::from(year.value()), true),
        // Year 1 before the common era is the year 0, which no field takes.
        (Some(year), Some(false)) => (1 - i64::from(year.value()), true),
        (Some(year), None) if year.digits() == 2 => {
            (windowed_year(year.value(), rules.today.year()), false)
        }
        (Some(year), None) if year.digits() >= 4 => (i64::from(year.value()), true),
        (Some(_), None) => return Reading::Incomplete,
    };
    let date = date(year, month, day.value());
    let complete = year_complete
        && match tokens.last() {
            None => false,
            Some(Token::Separator { start, end }) => lexicon
                .trailers
                .contains(&punctuation(&text[*start..*end]).as_str()),
            // The last field takes no other digit.
            Some(Token::Number(last)) => {
                let most = match fields.last() {
                    Some(DateField::Day) => 31,
                    Some(DateField::Month) => 12 + u32::from(date.is_none()),
                    _ => 0,
                };
                last.digits() >= 2 || last.value() * 10 > most
            }
            Some(_) => true,
        };
    finish(date, complete, rules)
}

static ISO: LazyLock<Regex> = LazyLock::new(|| regex(r"^([0-9]{4})-([0-9]{1,2})-([0-9]{1,2})$"));
static MONTH_FIRST: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^([A-Za-z]+)\s+([0-9]{1,2})(?:,?\s+([0-9]{4}))?$"));
static DAY_FIRST: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^([0-9]{1,2})\s+([A-Za-z]+)(?:,?\s+([0-9]{4}))?$"));
static NUMERIC: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^([0-9]{1,2})([-/.])([0-9]{1,2})(?:([-/.])([0-9]{4}))?$"));

/// Astryx's `parseDateInput`: ISO dates, English month names and numbers in
/// either order, whatever the locale.
fn read_anywhere(text: &str, lexicon: &DateLexicon, today: Date) -> Option<Date> {
    const MONTHS: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    let text = text.trim();
    let month_named = |name: &str| {
        let name = name.to_ascii_lowercase();
        let short = name.len() == 3 || name == "sept";
        MONTHS
            .iter()
            .position(|month| *month == name || (short && month.starts_with(&name)))
            .map(|month| month as u32 + 1)
    };
    let number = |text: &str| text.parse::<u32>().ok();
    let this_year = i64::from(today.year());
    let year = |found: Option<regex::Match<'_>>| match found {
        Some(year) => year.as_str().parse().ok(),
        None => Some(this_year),
    };
    if let Some(found) = ISO.captures(text) {
        return date(
            found[1].parse().ok()?,
            number(&found[2])?,
            number(&found[3])?,
        );
    }
    if let Some(found) = MONTH_FIRST.captures(text) {
        return date(
            year(found.get(3))?,
            month_named(&found[1])?,
            number(&found[2])?,
        );
    }
    if let Some(found) = DAY_FIRST.captures(text) {
        return date(
            year(found.get(3))?,
            month_named(&found[2])?,
            number(&found[1])?,
        );
    }
    let found = NUMERIC.captures(text)?;
    if found
        .get(4)
        .is_some_and(|second| *second.as_str() != found[2])
    {
        return None;
    }
    let (first, second) = (number(&found[1])?, number(&found[3])?);
    let position = |field| lexicon.order.iter().position(|other| *other == field);
    let day_first = match (first > 12, second > 12) {
        (true, true) => return None,
        (true, false) => true,
        (false, true) => false,
        (false, false) => position(DateField::Day) < position(DateField::Month),
    };
    let (day, month) = if day_first {
        (first, second)
    } else {
        (second, first)
    };
    date(year(found.get(5))?, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW_YEAR: Date = Date::constant(2026, 1, 1);

    fn read_in(locale: &str, text: &str) -> Reading {
        read(
            text,
            &Rules {
                locale,
                today: NEW_YEAR,
                allows: &|_| true,
            },
        )
    }

    fn answer(reading: Reading) -> String {
        let complete = |complete| if complete { " complete" } else { "" };
        match reading {
            Reading::Empty => "empty".into(),
            Reading::Incomplete => "incomplete".into(),
            Reading::Unreadable => "unreadable".into(),
            Reading::Nonexistent { complete: c } => format!("nonexistent{}", complete(c)),
            Reading::Refused { date, complete: c } => format!("refused {date}{}", complete(c)),
            Reading::Value { date, complete: c } => format!("value {date}{}", complete(c)),
        }
    }

    #[test]
    fn typed_dates_read_as_astryx_reads_them() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/intl-dates.json");
        let samples: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).expect("parity/intl-dates.json"))
                .expect("valid samples");
        let rows = samples["typed"].as_array().expect("typed dates");
        let misses: Vec<String> = rows
            .iter()
            .filter_map(|row| {
                let [locale, text, expected] = [0, 1, 2].map(|i| row[i].as_str().unwrap());
                let got = answer(read_in(locale, text));
                (got != expected).then(|| format!("{locale} {text:?}: {got} != {expected}"))
            })
            .collect();
        assert!(rows.len() > 4000, "only {} samples", rows.len());
        assert!(
            misses.is_empty(),
            "{} of {} differ from Astryx:\n{}",
            misses.len(),
            rows.len(),
            misses.join("\n")
        );
    }

    #[test]
    fn a_date_that_cannot_be_picked_is_refused() {
        let rules = Rules {
            locale: "en",
            today: NEW_YEAR,
            allows: &|date| date.month() == 1,
        };
        let date = Date::constant(2026, 2, 13);
        assert_eq!(
            read("2/13/2026", &rules),
            Reading::Refused {
                date,
                complete: true
            }
        );
        // Read day first, which only Enter or blur commits.
        assert_eq!(
            read("13/2/2026", &rules),
            Reading::Refused {
                date,
                complete: false
            }
        );
    }

    #[test]
    fn entry_errors_say_what_was_typed() {
        let date = Date::constant(2026, 2, 13);
        let error = DateInputEntryError::OutOfRange {
            text: "2/13/2026".into(),
            date,
        };
        assert_eq!(
            (error.kind(), error.text(), error.date()),
            ("outOfRange", "2/13/2026", Some(date))
        );
        let error = DateInputEntryError::Incomplete { text: "2/".into() };
        assert_eq!((error.kind(), error.date()), ("incomplete", None));
    }
}
