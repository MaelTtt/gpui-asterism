//! Chrome's `Intl` date data (`tokens.json` `dates`) as `DATE_LOCALES`.

use std::fmt::Write as _;

use serde_json::Value;

use super::Result;

/// The option bags `tools/token-export/dates.mjs` derives a pattern for, in
/// `DatePatterns` field order.
const PATTERNS: &[&str] = &[
    "date_short",
    "date",
    "date_long",
    "date_weekday",
    "date_full",
    "month_year",
    "date_time",
    "date_time_zone",
    "time",
    "time_zone",
    "clock_12",
    "clock_12_seconds",
    "clock_24",
    "clock_24_seconds",
    "full",
    "full_long",
];

const UNITS: &[&str] = &["second", "minute", "hour", "day", "month", "year"];

const PLURALS: &[&str] = &["zero", "one", "two", "few", "many", "other"];

pub(super) fn render(json: &Value, out: &mut String) -> Result<()> {
    let locales = json["dates"]
        .as_object()
        .ok_or("tokens.json has no date data")?;
    out.push_str(
        "\n/// How each of Astryx's locales writes dates and relative times, as the \
         pinned Chrome's `Intl` does: `en` and the translated catalogs' locales, \
         sorted by tag.\n\
         pub static DATE_LOCALES: &[DateLocale] = &[\n",
    );
    for (tag, data) in locales {
        let text = |value: &Value, what: &str| {
            value
                .as_str()
                .map(|s| format!("{s:?}"))
                .ok_or_else(|| format!("dates.{tag}: no {what}"))
        };
        let mut patterns = String::new();
        for name in PATTERNS {
            let pattern = text(&data["patterns"][name], &format!("{name} pattern"))?;
            write!(patterns, "{name}: {pattern}, ").map_err(|e| e.to_string())?;
        }
        let mut ranges = String::new();
        for differs in ["days", "months", "years"] {
            let range = &data["ranges"][differs];
            let what = format!("{differs} range");
            let (first, last) = (text(&range[0], &what)?, text(&range[1], &what)?);
            write!(ranges, "{differs}: ({first}, {last}), ").map_err(|e| e.to_string())?;
        }
        let mut offsets = String::new();
        for (field, key) in [
            ("zero", "zero"),
            ("positive_hours", "positiveHours"),
            ("positive_minutes", "positiveMinutes"),
            ("negative_hours", "negativeHours"),
            ("negative_minutes", "negativeMinutes"),
        ] {
            let template = text(&data["zoneOffsets"][key], &format!("{key} zone offset"))?;
            write!(offsets, "{field}: {template}, ").map_err(|e| e.to_string())?;
        }
        let mut zones = Vec::new();
        for entry in data["zoneNames"]
            .as_array()
            .ok_or_else(|| format!("dates.{tag}: no zone names"))?
        {
            let (Some(zone), Some(offset), Some(name)) =
                (entry[0].as_str(), entry[1].as_i64(), entry[2].as_str())
            else {
                return Err(format!(
                    "dates.{tag}: a zone name is not [zone, offset, name]"
                ));
            };
            zones.push(format!("({zone:?}, {offset}, {name:?})"));
        }
        let mut relative = String::new();
        for style in ["long", "narrow"] {
            let mut units = String::new();
            for unit in UNITS {
                let mut directions = String::new();
                for direction in ["past", "future"] {
                    let categories = data["relative"][style][unit][direction]
                        .as_object()
                        .ok_or_else(|| format!("dates.{tag}: no {style} {unit} {direction}"))?;
                    let mut pairs = Vec::new();
                    // CLDR order, so `other` comes last.
                    for category in PLURALS {
                        if let Some(pattern) = categories.get(*category) {
                            let pattern = text(pattern, "relative pattern")?;
                            pairs.push(format!("({category:?}, {pattern})"));
                        }
                    }
                    if pairs.len() != categories.len() {
                        return Err(format!("dates.{tag}: an unknown plural category"));
                    }
                    write!(directions, "{direction}: &[{}], ", pairs.join(", "))
                        .map_err(|e| e.to_string())?;
                }
                write!(units, "{unit}: RelativePatterns {{ {directions} }}, ")
                    .map_err(|e| e.to_string())?;
            }
            write!(relative, "relative_{style}: RelativeUnits {{ {units} }}, ")
                .map_err(|e| e.to_string())?;
        }
        let weekdays = (0..7)
            .map(|day| text(&data["weekdays"][day], "weekday header name"))
            .collect::<Result<Vec<_>>>()?;
        let month_capitalized = data["monthCapitalized"]
            .as_bool()
            .ok_or_else(|| format!("dates.{tag}: no monthCapitalized"))?;
        let typed = lexicon(&data["typed"]).map_err(|e| format!("dates.{tag}.typed: {e}"))?;
        let time = time_lexicon(&data["time"]).map_err(|e| format!("dates.{tag}.time: {e}"))?;
        writeln!(
            out,
            "    DateLocale {{ locale: {tag:?}, patterns: DatePatterns {{ {patterns} }}, \
             ranges: DateRangePatterns {{ {ranges} }}, month_capitalized: {month_capitalized}, weekdays: [{}], week: {}, \
             zone_offsets: ZoneOffsets {{ {offsets} }}, zone_names: &[{}], \
             {relative}now_long: {}, now_narrow: {}, yesterday: {}, \
             typed: DateLexicon {{ {typed} }}, time: TimeLexicon {{ {time} }} }},",
            weekdays.join(", "),
            text(&data["week"], "week name")?,
            zones.join(", "),
            text(&data["now"]["long"], "long now")?,
            text(&data["now"]["narrow"], "narrow now")?,
            text(&data["yesterday"], "yesterday")?,
        )
        .map_err(|e| e.to_string())?;
    }
    out.push_str("];\n");
    Ok(())
}

fn texts(value: &Value, what: &str) -> Result<Vec<String>> {
    value
        .as_array()
        .and_then(|texts| {
            texts
                .iter()
                .map(|text| text.as_str().map(str::to_owned))
                .collect()
        })
        .ok_or_else(|| format!("no {what}"))
}

/// The fields of a `TimeLexicon` (`tools/token-export/typed-times.mjs`).
fn time_lexicon(json: &Value) -> Result<String> {
    let day_periods = json["dayPeriods"]
        .as_array()
        .ok_or("no dayPeriods")?
        .iter()
        .map(|period| {
            let (word, afternoon) = (period[0].as_str()?, period[1].as_bool()?);
            Some(format!("({word:?}, {afternoon})"))
        })
        .collect::<Option<Vec<_>>>()
        .ok_or("a day period is not [word, is afternoon]")?;
    Ok(format!(
        "twelve_hour: {}, separators: &{:?}, day_periods: &[{}]",
        json["twelveHour"].as_bool().ok_or("no twelveHour")?,
        texts(&json["separators"], "separators")?,
        day_periods.join(", "),
    ))
}

/// The fields of a `DateLexicon` (`tools/token-export/typed-dates.mjs`).
fn lexicon(json: &Value) -> Result<String> {
    let order = |key: &str| -> Result<String> {
        let fields = texts(&json[key], key)?
            .iter()
            .map(|field| match field.as_str() {
                "year" => Ok("DateField::Year"),
                "month" => Ok("DateField::Month"),
                "day" => Ok("DateField::Day"),
                _ => Err(format!("{key}: an unknown field {field}")),
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(format!("[{}]", fields.join(", ")))
    };
    let mut words: Vec<(&str, &str)> = json["words"]
        .as_object()
        .ok_or("no words")?
        .iter()
        .map(|(text, meaning)| Some((text.as_str(), meaning.as_str()?)))
        .collect::<Option<_>>()
        .ok_or("a word with no meaning")?;
    // The parser takes the first word that fits.
    words.sort_by_key(|(text, _)| (std::cmp::Reverse(text.chars().count()), *text));
    let words = words
        .into_iter()
        .map(|(text, meaning)| {
            let (kind, weekday) = match meaning.strip_suffix(" weekday") {
                Some(kind) => (kind, true),
                None => (meaning, false),
            };
            let kind = match kind {
                "era ce" => "CommonEra".to_owned(),
                "era bce" => "BeforeCommonEra".to_owned(),
                "year marker" => "YearMarker".to_owned(),
                "word" => "Filler".to_owned(),
                _ => kind
                    .strip_prefix("month ")
                    .and_then(|month| month.parse::<u8>().ok())
                    .filter(|month| (1..=12).contains(month))
                    .map(|month| format!("Month({month})"))
                    .ok_or_else(|| format!("{text}: an unknown meaning {meaning}"))?,
            };
            Ok(format!(
                "DateWord::new({text:?}, DateWordMeaning::{kind}, {weekday})"
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let templates = json["monthTemplates"]
        .as_array()
        .ok_or("no monthTemplates")?
        .iter()
        .map(
            |template| match texts(template, "month template")?.as_slice() {
                [before, after] => Ok(format!("({before:?}, {after:?})")),
                _ => Err("a month template is not [before, after]".to_owned()),
            },
        )
        .collect::<Result<Vec<_>>>()?;
    Ok(format!(
        "order: {}, name_order: {}, words: &[{}], month_templates: &[{}], \
         trailers: &{:?}, separators: &{:?}",
        order("order")?,
        order("nameOrder")?,
        words.join(", "),
        templates.join(", "),
        texts(&json["trailers"], "trailers")?,
        texts(&json["separators"], "separators")?,
    ))
}
