/**
 * What Astryx's time fields read in each locale: the symbols its
 * `utils/timeFormat.ts` learns from the pinned Chrome's `Intl`, and that
 * module's answers for texts people type, which the Rust port is tested with.
 *
 * Per locale, `exportTypedTimes` gives:
 * - `twelveHour`: whether the locale's own hour cycle has twelve hours.
 * - `separators`: what stands between two numbers of a time, besides ":".
 * - `dayPeriods`: `[word, is afternoon]`, longest first.
 *
 * The texts are in the parser's normal form. Astryx keeps these symbols to
 * itself, so `lexicon` follows its `getLocaleTimeSymbols`.
 *
 * `samples` are `[locale, text, time, time with seconds, complete]`, where a
 * text that names no time gives "", and `complete` has a digit for each of
 * 12-hour, 12-hour with seconds, 24-hour and 24-hour with seconds: 1 where
 * the text holds every part of a time.
 */

import {evaluateInChrome} from '../parity-web/chrome.mjs';
import {utilsScript} from './typed-dates.mjs';

// Evaluated in Chrome after the script that defines `astryxTimes`.
function extract(locales) {
  const {INVISIBLE_CHARS, formatLocaleTime, isLocaleTimeComplete, parseLocaleTime, resolveHourFormat, toAsciiDigits} =
    globalThis.astryxTimes;
  const FORMATS = [['12h', false], ['12h', true], ['24h', false], ['24h', true]];
  const at = (hour, minute, second) => new Date(Date.UTC(2000, 0, 1, hour, minute, second));
  const formatter = (locale, cycle, seconds) =>
    new Intl.DateTimeFormat(locale, {
      hour: cycle === '12h' ? 'numeric' : '2-digit',
      minute: '2-digit',
      second: seconds ? '2-digit' : undefined,
      hourCycle: cycle === '12h' ? 'h12' : 'h23',
      timeZone: 'UTC',
    });
  const normalize = text => {
    const folded = text.normalize('NFKC').replace(INVISIBLE_CHARS, '').replace(/[\u00A0\u2007\u202F]/g, ' ');
    return toAsciiDigits(folded).toLowerCase().trim();
  };

  function lexicon(locale) {
    const separators = new Set();
    for (const [cycle, seconds] of FORMATS) {
      const parts = formatter(locale, cycle, seconds).formatToParts(at(13, 30, 5));
      const numbers = parts.flatMap(({type}, i) => (['hour', 'minute', 'second'].includes(type) ? [i] : []));
      parts.forEach(({type, value}, i) => {
        const text = normalize(value);
        if (type !== 'literal' || text === '' || text === ':') return;
        if (i < numbers[0] || i > numbers.at(-1)) {
          throw new Error(`${locale}: the time parser does not know a word around the numbers (${text})`);
        }
        separators.add(text);
      });
    }
    const twelve = formatter(locale, '12h', false);
    if (normalize(twelve.format(at(2, 0, 0))) === normalize(twelve.format(at(14, 0, 0)))) {
      throw new Error(`${locale}: the time formatter does not know a twelve-hour clock without day periods`);
    }
    // A word on both sides of noon does not say which half it means.
    const sides = new Map();
    for (let hour = 0; hour < 24; hour++) {
      const word = normalize(twelve.formatToParts(at(hour, 0, 0)).find(p => p.type === 'dayPeriod')?.value ?? '');
      if (word !== '') sides.set(word, (sides.get(word) ?? new Set()).add(hour >= 12));
    }
    return {
      twelveHour: resolveHourFormat(locale) === '12h',
      separators: [...separators],
      dayPeriods: [...sides]
        .filter(([, seen]) => seen.size === 1)
        .map(([word, seen]) => [word, seen.has(true)])
        .sort(([a], [b]) => b.length - a.length),
    };
  }

  // What people type anywhere, in no locale's own way.
  const TYPED = [
    '', '  ', '0', '2', '9', '12', '13', '23', '24', '99', '130', '1430', '2460', '0230', '143015', '143060', '14301',
    '2:', '2:3', '2:30', '02:30', '14:3', '14:30', '14:60', '24:00', '25:99', '2:30:', '2:30:1', '2:30:15', '14:30:15',
    '14:30:60', '1:2:3:4', ' 14:30 ', '14 : 30', '14: 30', '-1:30', '1:-5', '+2:30', '2x:30', '2:30x', 'x:30',
    '2.30', '14.30', '14.30.15', '14,30', '14h30', '14 h 30', '14h', '14-30', '14 30',
    '2a', '2p', '2 a', '2pm', '2 pm', '2 PM', '2 p.m.', '2 p.m', '2 a.m.', '12am', '12 pm', '0pm', '13pm', '13 am', '1230am',
    '0230pm', '1430pm', '023015 pm', '2:3 pm', '2:30p', '2:30 p', '2:30pm', '2:30 PM', '2:30 p.m.', '2:30:15 pm', '12:30 am',
    '12:30 pm', '0:30 pm', '14:30 pm', 'pm', 'a', 'pm 2:30', 'am 2:30', '2:30 am pm', '2:30 stop',
    'noon', 'now', 'hello', '２:３０', '１４：３０', '١٤:٣٠', '२:३०', '\u200e2:30', '2:30\u202fPM', '2:30\u00a0pm',
  ];

  const lexicons = {};
  const samples = [];
  for (const locale of locales) {
    lexicons[locale] = lexicon(locale);
    const texts = new Set(TYPED);
    for (const [cycle, seconds] of FORMATS) {
      for (const time of ['00:05:09', '06:30:00', '09:00:00', '12:00:00', '14:30:15', '18:45:00', '20:07:08', '23:59:59']) {
        texts.add(formatLocaleTime(time, locale, cycle, seconds));
        texts.add(formatter(locale, cycle, seconds).format(at(...time.split(':').map(Number))));
      }
      // Each step of typing a time.
      const chars = [...formatLocaleTime('14:30:15', locale, cycle, seconds)];
      for (let n = 1; n < chars.length; n++) texts.add(chars.slice(0, n).join(''));
    }
    texts.add(formatLocaleTime('14:30', locale, '12h').toLocaleUpperCase(locale));
    // Its day periods, on either side.
    for (const [word] of lexicons[locale].dayPeriods) {
      for (const text of [`${word} 2:30`, `2:30 ${word}`, `2:30${word}`, `2${word}`, word]) texts.add(text);
    }
    for (const text of texts) {
      samples.push([
        locale,
        text,
        parseLocaleTime(text, locale) ?? '',
        parseLocaleTime(text, locale, true) ?? '',
        FORMATS.map(([cycle, seconds]) => Number(isLocaleTimeComplete(text, locale, cycle, seconds))).join(''),
      ]);
    }
  }
  return {lexicons, samples};
}

/** Each locale's time symbols and parser samples (see the file comment). */
export async function exportTypedTimes(locales) {
  const script = await utilsScript(
    'astryxTimes',
    `
      export {formatLocaleTime, isLocaleTimeComplete, parseLocaleTime, resolveHourFormat} from './timeFormat.js';
      export {INVISIBLE_CHARS, toAsciiDigits} from './unicodeDigits.js';
    `,
  );
  return evaluateInChrome(extract, locales, script);
}
