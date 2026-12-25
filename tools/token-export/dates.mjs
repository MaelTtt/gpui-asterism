/**
 * Chrome's `Intl` date data for Astryx's locales: what Timestamp (and the
 * date components after it) write, read from the pinned Chrome the parity
 * check compares against, so every run exports the same data.
 *
 * Per locale, `exportDates` gives:
 * - `patterns`: the CLDR pattern `Intl.DateTimeFormat` picks for each option
 *   bag Astryx formats an instant with, rebuilt from `formatToParts`
 *   (Gregorian). ICU4X fills them in, with its own names, on the Rust side.
 * - `ranges`: how `formatRange` writes two dates whose days, months or years
 *   differ, as the pattern of its first date, then that of its last.
 * - `zoneOffsets`: how a zone without a short name of its own is written
 *   (`GMT-7`, `UTC−3:30`), with `{h}` and `{mm}` for the offset's hours and
 *   minutes; and `zoneNames`, every short name that is not that, as
 *   `[zone, offset seconds, name]` for each zone in January and July.
 * - `relative`: `Intl.RelativeTimeFormat`'s pattern per style, unit,
 *   direction and plural category, with `{0}` for the number, and `now` and
 *   `yesterday`, its words with `numeric: 'auto'`.
 * - `week`: the name of the "week of year" field, and, from Astryx's own CLDR
 *   tables, `weekdays` (Calendar's header names, Sunday first) and
 *   `monthCapitalized` (whether a month standing alone starts with a capital).
 *
 * `samples` are `Intl`'s own output for a few instants, zones and counts,
 * which the Rust tests compare their formatting with, and Astryx's own month
 * labels and day names for the first of each month.
 */

import {evaluateInChrome} from '../parity-web/chrome.mjs';

// Astryx's `exports` map hides these modules, so they are read from its files.
const astryx = module => import(new URL(`node_modules/@astryxdesign/core/dist/${module}.js`, import.meta.url));

// Evaluated in Chrome: self-contained.
function extract(locales) {
  const DIGITS = /^\p{Nd}+$/u;
  const TIME = {hour: 'numeric', minute: '2-digit'};
  // Astryx's option bags (Timestamp/formatInstant.ts, utils/plainDate.ts).
  const BAGS = {
    date_short: {month: 'short', day: 'numeric'},
    date: {month: 'short', day: 'numeric', year: 'numeric'},
    date_long: {year: 'numeric', month: 'long', day: 'numeric'},
    date_weekday: {weekday: 'short', month: 'short', day: 'numeric', year: 'numeric'},
    date_full: {weekday: 'long', year: 'numeric', month: 'long', day: 'numeric'},
    month_year: {year: 'numeric', month: 'long'},
    date_time: {year: 'numeric', month: 'short', day: 'numeric', ...TIME},
    date_time_zone: {year: 'numeric', month: 'short', day: 'numeric', ...TIME, timeZoneName: 'short'},
    time: TIME,
    time_zone: {...TIME, timeZoneName: 'short'},
    // `timeFormatter` in utils/timeFormat.ts, for a time field.
    clock_12: {hour: 'numeric', minute: '2-digit', hourCycle: 'h12'},
    clock_12_seconds: {hour: 'numeric', minute: '2-digit', second: '2-digit', hourCycle: 'h12'},
    clock_24: {hour: '2-digit', minute: '2-digit', hourCycle: 'h23'},
    clock_24_seconds: {hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23'},
    full: {year: 'numeric', month: 'long', day: 'numeric', hour: 'numeric', minute: '2-digit', second: '2-digit', timeZoneName: 'short'},
    full_long: {year: 'numeric', month: 'long', day: 'numeric', hour: 'numeric', minute: '2-digit', second: '2-digit', timeZoneName: 'long'},
  };
  const UNITS = ['second', 'minute', 'hour', 'day', 'month', 'year'];
  const format = (locale, bag, timeZone = 'UTC') =>
    new Intl.DateTimeFormat(locale, {...bag, timeZone, calendar: 'gregory'});
  const quote = s => `'${s.replaceAll("'", "''")}'`;

  const MONTHS = Array.from({length: 12}, (_, month) => Date.UTC(2026, month, 1));
  const monthNames = (locale, bag) =>
    MONTHS.map(instant => format(locale, bag).formatToParts(instant).find(p => p.type === 'month').value);

  function pattern(locale, bag) {
    const f = format(locale, bag);
    // Without a day, some locales take a month's stand-alone name.
    const standalone =
      bag.month === 'long' && !bag.day &&
      monthNames(locale, bag).join() !== monthNames(locale, BAGS.date_long).join();
    const cycle = f.resolvedOptions().hourCycle;
    // 5 January 2025, 06:07:08: a one-digit day, month, hour, minute and
    // second show how far each is padded.
    const parts = f.formatToParts(Date.UTC(2025, 0, 5, 6, 7, 8));
    // A flexible day period (B) names more than morning and afternoon.
    const periods = new Set(
      [0, 6, 9, 11].map(h => f.formatToParts(Date.UTC(2025, 0, 5, h, 30)).find(p => p.type === 'dayPeriod')?.value),
    );
    return parts
      .map(({type, value}) => {
        const n = DIGITS.test(value) ? value.length : 0;
        switch (type) {
          case 'literal': return quote(value);
          case 'year': return n === 2 ? 'yy' : 'y';
          case 'month': return n ? 'M'.repeat(n) : standalone ? 'LLLL' : bag.month === 'long' ? 'MMMM' : 'MMM';
          case 'day': return 'd'.repeat(n);
          case 'weekday': return bag.weekday === 'long' ? 'EEEE' : 'EEE';
          case 'hour': return {h12: 'h', h23: 'H', h11: 'K', h24: 'k'}[cycle].repeat(n);
          case 'minute': return 'm'.repeat(n);
          case 'second': return 's'.repeat(n);
          case 'dayPeriod': return periods.size > 1 ? 'B' : 'a';
          case 'timeZoneName': return bag.timeZoneName === 'long' ? 'zzzz' : 'z';
          default: throw new Error(`${locale}: no pattern field for the ${type} part`);
        }
      })
      .join('');
  }

  // Two dates whose days, months or years are the first to differ, each
  // with a one-digit day and month.
  const RANGES = {
    days: [Date.UTC(2025, 0, 3), Date.UTC(2025, 0, 5)],
    months: [Date.UTC(2025, 0, 3), Date.UTC(2025, 1, 5)],
    years: [Date.UTC(2025, 0, 3), Date.UTC(2026, 1, 5)],
  };

  // A range written with the `date` bag, as the pattern filled in with its
  // first date, then the one filled in with its last: a field both share
  // reads the same in either. The first date ends at the last field written
  // again later; Chrome's own `source` credits a Persian first month to both.
  function range(locale, [start, end]) {
    const parts = format(locale, BAGS.date).formatRangeToParts(start, end);
    const again = ({type}, i) => type !== 'literal' && parts.slice(i + 1).some(later => later.type === type);
    const split = parts.findLastIndex(again) + 1;
    if (split === 0) throw new Error(`${locale}: a range writes no field twice`);
    const written = parts.map(({type, value}) => {
      const n = DIGITS.test(value) ? value.length : 0;
      switch (type) {
        case 'literal': return quote(value);
        case 'year': return n === 2 ? 'yy' : 'y';
        case 'month': return n ? 'M'.repeat(n) : 'MMM';
        case 'day': return 'd'.repeat(n);
        default: throw new Error(`${locale}: no range field for the ${type} part`);
      }
    });
    return [written.slice(0, split).join(''), written.slice(split).join('')];
  }

  const part = (f, instant, type) => f.formatToParts(instant).find(p => p.type === type)?.value ?? null;

  // A zone's short name ("PDT", "GMT-7").
  const shortZone = (locale, timeZone, instant) =>
    part(format(locale, {timeZoneName: 'short'}, timeZone), instant, 'timeZoneName');

  // Every zone, with its offset in seconds in January and July.
  const SEASONS = [Date.UTC(2025, 0, 15, 12), Date.UTC(2025, 6, 15, 12)];
  const ZONE_OFFSETS = [...Intl.supportedValuesOf('timeZone'), 'UTC'].map(zone => {
    const f = format('en-US', {year: 'numeric', month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric', second: 'numeric', hourCycle: 'h23'}, zone);
    return [
      zone,
      SEASONS.map(instant => {
        const wall = Object.fromEntries(f.formatToParts(instant).filter(p => p.type !== 'literal').map(p => [p.type, Number(p.value)]));
        const local = Date.UTC(wall.year, wall.month - 1, wall.day, wall.hour, wall.minute, wall.second);
        return [instant, Math.round((local - instant) / 1000)];
      }),
    ];
  });

  function zones(locale) {
    const digits = n => new Intl.NumberFormat(locale, {useGrouping: false}).format(n);
    // Offsets whose hours and minutes share no digit, so each is found.
    const template = (offset, h, mm) => {
      let name = shortZone(locale, offset, 0);
      if (mm != null) name = name.replace(digits(mm), '{mm}');
      return h == null ? name : name.replace(digits(h), '{h}');
    };
    const offsets = {
      zero: template('+00:00'),
      positiveHours: template('+01:00', 1),
      positiveMinutes: template('+05:45', 5, 45),
      negativeHours: template('-07:00', 7),
      negativeMinutes: template('-09:30', 9, 30),
    };
    const pad = n => digits(0).repeat(n < 10 ? 1 : 0) + digits(n);
    const offsetName = seconds => {
      if (seconds === 0) return offsets.zero;
      const h = Math.floor(Math.abs(seconds) / 3600);
      const m = Math.floor(Math.abs(seconds) / 60) % 60;
      const key = (seconds > 0 ? 'positive' : 'negative') + (m ? 'Minutes' : 'Hours');
      return offsets[key].replace('{h}', digits(h)).replace('{mm}', pad(m));
    };
    for (const [zone, expected] of [['+12:45'], ['-03:30'], ['+10:00'], ['-11:00']].map(([z]) => [z, shortZone(locale, z, 0)])) {
      const [sign, h, m] = zone.match(/([+-])(\d+):(\d+)/).slice(1);
      const seconds = (sign === '-' ? -1 : 1) * (Number(h) * 3600 + Number(m) * 60);
      if (offsetName(seconds) !== expected) {
        throw new Error(`${locale}: offset ${zone} reads ${expected}, not ${offsetName(seconds)}`);
      }
    }
    const names = [];
    const seen = new Set();
    for (const [zone, seasons] of ZONE_OFFSETS) {
      const f = format(locale, {timeZoneName: 'short'}, zone);
      for (const [instant, offset] of seasons) {
        const name = part(f, instant, 'timeZoneName');
        const key = `${zone} ${offset}`;
        if (name !== offsetName(offset) && !seen.has(key)) {
          seen.add(key);
          names.push([zone, offset, name]);
        }
      }
    }
    return {zoneOffsets: offsets, zoneNames: names};
  }

  function relative(locale) {
    // Up to three counts in each plural category, under 1000 so no digit
    // group splits the number.
    const plural = new Intl.PluralRules(locale);
    const counts = {};
    for (let n = 0; n < 1000; n++) {
      const category = plural.select(n);
      counts[category] ??= [];
      if (counts[category].length < 3) counts[category].push(n);
    }
    const out = {};
    for (const style of ['long', 'narrow']) {
      const f = new Intl.RelativeTimeFormat(locale, {style, numeric: 'always'});
      out[style] = {};
      for (const unit of UNITS) {
        out[style][unit] = {};
        for (const [direction, sign] of [['past', -1], ['future', 1]]) {
          const patterns = {};
          for (const [category, ns] of Object.entries(counts).sort()) {
            const written = new Set(
              ns.map(n => {
                let text = '';
                let inNumber = false;
                for (const p of f.formatToParts(sign * n, unit)) {
                  if (p.type === 'literal') {
                    text += p.value;
                    inNumber = false;
                  } else if (!inNumber) {
                    text += '{0}';
                    inNumber = true;
                  }
                }
                return text;
              }),
            );
            if (written.size !== 1) {
              throw new Error(`${locale} ${style} ${unit} ${direction} ${category}: ${[...written].join(' | ')}`);
            }
            patterns[category] = [...written][0];
          }
          out[style][unit][direction] = patterns;
        }
      }
    }
    const auto = style => new Intl.RelativeTimeFormat(locale, {style, numeric: 'auto'});
    return {
      relative: out,
      now: {long: auto('long').format(0, 'second'), narrow: auto('narrow').format(0, 'second')},
      yesterday: auto('long').format(-1, 'day'),
    };
  }

  const INSTANTS = [1742565113, 1733198706];
  const ZONES = ['UTC', 'America/Los_Angeles', 'America/St_Johns', 'Asia/Kolkata', 'Europe/London', 'Europe/Paris'];
  const COUNTS = [-1, -2, -3, -5, -11, -21, -101, 1, 2, 3, 5, 21];
  const RANGE_SAMPLES = [
    ['2025-03-03', '2025-03-03'],
    ['2025-03-03', '2025-03-05'],
    ['2025-03-21', '2025-12-04'],
    ['2024-12-30', '2025-01-02'],
  ];
  const dates = {};
  const samples = {formats: [], relative: [], months: [], ranges: []};
  for (const locale of locales) {
    dates[locale] = {
      patterns: Object.fromEntries(Object.entries(BAGS).map(([name, bag]) => [name, pattern(locale, bag)])),
      ranges: Object.fromEntries(Object.entries(RANGES).map(([differs, dates]) => [differs, range(locale, dates)])),
      ...zones(locale),
      ...relative(locale),
      week: new Intl.DisplayNames(locale, {type: 'dateTimeField'}).of('weekOfYear'),
    };
    for (const instant of MONTHS) {
      const [month, day] = [BAGS.month_year, BAGS.date_full].map(bag => format(locale, bag).format(instant));
      samples.months.push([locale, new Date(instant).toISOString().slice(0, 10), month, day]);
    }
    for (const [start, end] of RANGE_SAMPLES) {
      samples.ranges.push([locale, start, end, format(locale, BAGS.date).formatRange(Date.parse(start), Date.parse(end))]);
    }
    for (const seconds of INSTANTS) {
      for (const zone of ZONES) {
        for (const [name, bag] of Object.entries(BAGS)) {
          samples.formats.push([locale, name, seconds, zone, format(locale, bag, zone).format(seconds * 1000)]);
        }
        const zoneName = part(format(locale, {timeZoneName: 'long'}, zone), seconds * 1000, 'timeZoneName');
        samples.formats.push([locale, 'zone_long', seconds, zone, zoneName]);
      }
    }
    for (const style of ['long', 'narrow']) {
      const f = new Intl.RelativeTimeFormat(locale, {style, numeric: 'always'});
      for (const unit of UNITS) for (const n of COUNTS) samples.relative.push([locale, style, unit, n, f.format(n, unit)]);
    }
  }
  return {dates, samples};
}

/** Chrome's date data and samples for `locales` (see the file comment). */
export async function exportDates(locales) {
  const {dates, samples} = await evaluateInChrome(extract, locales);
  const {weekdayHeaderNamesByLocale} = await astryx('Calendar/weekdayHeaderNames.generated');
  const {getWeekdayHeaderNames} = await astryx('Calendar/getWeekdayHeaderNames');
  const {standaloneMonthCapitalLanguages} = await astryx('utils/standaloneMonthCapitals.generated');
  for (const locale of locales) {
    const {language} = new Intl.Locale(locale);
    // Without a row of its own, Astryx asks the browser, and this is Node.
    if (!(locale in weekdayHeaderNamesByLocale) && !(language in weekdayHeaderNamesByLocale)) {
      throw new Error(`${locale}: Astryx has no weekday header names`);
    }
    dates[locale].weekdays = getWeekdayHeaderNames(locale);
    dates[locale].monthCapitalized = standaloneMonthCapitalLanguages.has(language);
  }
  // Astryx's `plainDateFormatStandaloneMonthYear`.
  for (const row of samples.months) {
    if (dates[row[0]].monthCapitalized) {
      const [first] = row[2];
      row[2] = first.toLocaleUpperCase(row[0]) + row[2].slice(first.length);
    }
  }
  return {dates, samples};
}
