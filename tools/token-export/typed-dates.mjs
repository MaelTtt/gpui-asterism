/**
 * What Astryx's date fields read in each locale: the lexicon its own parser
 * (`utils/calendarDateParser.ts`) learns from the pinned Chrome's `Intl`,
 * Gregorian only, and that parser's answers for texts people type, which the
 * Rust port is tested with.
 *
 * Per locale, `exportTypedDates` gives:
 * - `order` and `nameOrder`: the fields of a numeric date and of one with a
 *   month name, in the order they are written.
 * - `words`: every word a date may hold, with what it means: `month 3`,
 *   `era ce`, `era bce`, `year marker` (a word after a year), or `word`, to
 *   pass over. A month or era that is also a weekday's name says so:
 *   `month 3 weekday`.
 * - `monthTemplates`: the text around a month's number ("月" after it).
 * - `trailers` and `separators`: the punctuation that ends a date, and that
 *   its numbers can mix.
 *
 * `samples` are `[locale, text, answer]`, typed on 1 January 2026.
 */

import {fileURLToPath} from 'node:url';

import {build} from 'esbuild';

import {evaluateInChrome} from '../parity-web/chrome.mjs';

const UTILS = fileURLToPath(new URL('node_modules/@astryxdesign/core/dist/utils/', import.meta.url));

/**
 * A script that defines `globalName` as what `contents` exports from
 * Astryx's `utils`, whose modules its `exports` map hides.
 */
export async function utilsScript(globalName, contents) {
  const {outputFiles} = await build({
    stdin: {contents, resolveDir: UTILS},
    bundle: true,
    write: false,
    format: 'iife',
    globalName,
    logLevel: 'error',
  });
  return outputFiles[0].text;
}

// Evaluated in Chrome after the script that defines `astryxDates`.
function extract(locales) {
  const {getCalendarDateLexicon, normalizeDateText, parseCalendarDate, parseDateInput} = globalThis.astryxDates;
  const RealDate = Date;
  // The parsers read today's date, and hand text they do not know to V8's
  // `Date`, whose own date formats the Rust port does not have.
  class TypedOnNewYear extends RealDate {
    constructor(...args) {
      if (args.length === 0) super(2026, 0, 1, 12);
      else if (typeof args[0] === 'string') super(NaN);
      else super(...args);
    }
  }

  function lexicon(locale) {
    const lex = getCalendarDateLexicon(locale, 'gregory');
    // What the Rust parser leaves out, as no locale needs it yet.
    const unported = {
      'leap months': lex.leapMarkers.size > 0 || lex.isNumericMonthOrdinal || lex.monthTemplates.some(t => t.isLeap),
      'a word for a year': lex.yearAliases.size > 0,
      'a name for two months': [...lex.months.values()].some(codes => codes.size !== 1),
    };
    for (const [what, found] of Object.entries(unported)) {
      if (found) throw new Error(`${locale}: the date parser does not know ${what}`);
    }
    const NOT_WORDS = /[\d\p{P}\p{S}]+/gu;
    const meaning = text => {
      const weekday = lex.weekdays.has(text.replace(NOT_WORDS, '')) ? ' weekday' : '';
      // In the order `wordToken` looks a word up.
      if (lex.months.has(text)) return `month ${Number([...lex.months.get(text)][0].slice(1))}${weekday}`;
      if (lex.eras.has(text)) return `era ${lex.eras.get(text)}${weekday}`;
      return lex.yearMarkers.has(text) ? 'year marker' : 'word';
    };
    return {
      order: lex.order,
      nameOrder: lex.nameOrder,
      words: Object.fromEntries(lex.vocabulary.map(text => [text, meaning(text)])),
      monthTemplates: lex.monthTemplates.map(({pre, post}) => [pre, post]),
      trailers: [...lex.trailers],
      separators: [...lex.separators],
    };
  }

  // `useTypedDate`'s `parse`, for the Gregorian calendar and no constraint.
  function parse(text, locale) {
    const result = parseCalendarDate(text, getCalendarDateLexicon(locale, 'gregory'));
    if (result.kind !== 'unreadable' && result.kind !== 'nonexistent') return result;
    const date = parseDateInput(text, locale);
    return date == null ? result : {kind: 'value', date, isComplete: false};
  }
  const pad = (n, width) => String(n).padStart(width, '0');
  const answer = ({kind, date, isComplete}) =>
    [kind, date && `${pad(date.year, 4)}-${pad(date.month, 2)}-${pad(date.day, 2)}`, isComplete && 'complete']
      .filter(Boolean)
      .join(' ');

  const NUMERIC = {year: 'numeric', month: 'numeric', day: 'numeric'};
  const SHORT = {year: 'numeric', month: 'short', day: 'numeric'};
  const LONG = {year: 'numeric', month: 'long', day: 'numeric'};
  const WEEKDAY = {...SHORT, weekday: 'short'};
  const FULL = {...LONG, weekday: 'long'};
  const write = (locale, bag, [year, month, day]) =>
    new Intl.DateTimeFormat(locale, {...bag, calendar: 'gregory', timeZone: 'UTC'}).format(RealDate.UTC(year, month - 1, day));
  // What people type anywhere, in no locale's own way.
  const TYPED = [
    '', '  ', '0', '1', '12', '2026', '1/', '1/2', '01/02', '13/5', '5/13', '1/2/', '1/2/2', '1/2/26', '1/2/202',
    '1/2/2026', '01/02/2026', '1.2.2026', '1-2-2026', '1/2-2026', '1 2 2026', '13/5/2026', '5/13/2026', '13/13/2026',
    '0/5/2026', '32/1/2026', '30/2/2026', '2/30/2026', '29/2/2025', '31/4/2026', '4/31/2026', '1/2/45', '1/2/46',
    '1/2/0000', '1/2/12026', '2026-1-5', '2026-01-05', '2026-01-0', '2026-02-30', '2026/3/4', '2026.03.04', '20260105',
    'jan', 'ja', 'janu', 'jan 5', '5 jan', 'jan 5 26', 'jan 5 2026', 'jan 5, 2026', '5 january 2026', 'JAN 5, 2026',
    'jan 32 2026', 'feb 30 2026', 'jan 5 202', 'ma 5 2026', 'mar 5 2026', 'sept 5 2026', 'jan feb 5', 'jan 1 2 3',
    'mon, jan 5, 2026', 'monday', 'jan 5 2026 ad', 'jan 5 44 bc', 'ad', 'hello', 'jan 5 hello', '5th jan 2026',
    'today', '1/2/2026/3', '//', '１/２/２０２６', '١/٢/٢٠٢٦', '१/२/२०२६', '\u200e1/2/2026',
  ];

  const lexicons = Object.fromEntries(locales.map(locale => [locale, lexicon(locale)]));
  const samples = [];
  globalThis.Date = TypedOnNewYear;
  try {
    for (const locale of locales) {
      const texts = new Set(TYPED);
      for (let month = 1; month <= 12; month++) {
        for (const bag of [SHORT, LONG]) texts.add(write(locale, bag, [2026, month, month + 1]));
      }
      for (const date of [[2024, 2, 29], [1999, 12, 31], [2026, 5, 4]]) {
        for (const bag of [NUMERIC, WEEKDAY, FULL]) texts.add(write(locale, bag, date));
      }
      // Each step of typing a date.
      for (const [bag, date] of [[LONG, [2026, 3, 21]], [SHORT, [2026, 9, 8]], [NUMERIC, [2026, 11, 23]]]) {
        const chars = [...write(locale, bag, date)];
        for (let n = 1; n <= chars.length; n++) texts.add(chars.slice(0, n).join(''));
      }
      texts.add(write(locale, LONG, [2026, 3, 21]).toLocaleUpperCase(locale));
      texts.add(normalizeDateText(write(locale, LONG, [2026, 8, 2]), locale));
      for (const text of texts) samples.push([locale, text, answer(parse(text, locale))]);
    }
  } finally {
    globalThis.Date = RealDate;
  }
  return {lexicons, samples};
}

/** Each locale's lexicon and parser samples (see the file comment). */
export async function exportTypedDates(locales) {
  const script = await utilsScript(
    'astryxDates',
    `
      export {getCalendarDateLexicon, normalizeDateText, parseCalendarDate} from './calendarDateParser.js';
      export {parseDateInput} from './dateParser.js';
    `,
  );
  return evaluateInChrome(extract, locales, script);
}
