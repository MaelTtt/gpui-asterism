/**
 * Where the pinned Chrome breaks a line between two characters, for the test
 * that compares Rust's `line_break` with it. Chrome departs from UAX #14
 * between ASCII characters, and follows a newer version of it elsewhere than
 * the Rust crate does.
 *
 * For each text around the pair (`a…a`, `1…1` or nothing) and each first
 * character, the second characters a line can start with after it.
 */

import {evaluateInChrome} from '../parity-web/chrome.mjs';

const AROUND = ['a', '1', ''];
const ASCII = Array.from({length: 94}, (_, i) => String.fromCharCode(33 + i));
const OTHERS = ['é', '’', '“', '”', '—', '–', '…', '字', '。', '」', '「', '\u00a0', '🙂'];

function measure({around, chars}) {
  const line = document.createElement('div');
  line.style.cssText = 'width: 0; font: 16px sans-serif';
  const text = document.createTextNode('');
  line.append(text);
  document.body.append(line);
  const range = document.createRange();
  const top = (start, end) => {
    range.setStart(text, start);
    range.setEnd(text, end);
    return range.getBoundingClientRect().top;
  };
  const breaks = (side, last, next) => {
    text.data = side + last + next + side;
    const start = side.length;
    const middle = start + last.length;
    return top(middle, middle + next.length) > top(start, middle) + 5;
  };
  return Object.fromEntries(
    around.map(side => [
      side,
      Object.fromEntries(chars.map(last => [last, chars.filter(next => breaks(side, last, next)).join('')])),
    ]),
  );
}

export function lineBreaks() {
  return evaluateInChrome(measure, {around: AROUND, chars: [...ASCII, ...OTHERS]});
}
