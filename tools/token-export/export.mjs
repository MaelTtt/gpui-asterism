/**
 * Exports every published Astryx theme as static, typed token values.
 *
 * Values come only from Astryx core's own `resolveThemeTokens`, once per
 * mode, so this script never re-implements theme logic. Component restyling
 * (`theme.components`) resolves against those same tokens. CSS values convert
 * through `vendor/css-values.mjs`, the converter Astryx's native Swift
 * generator uses. Status icons come from rendering each theme's icon
 * registry. Date formats come from the pinned Chrome's `Intl`
 * (`dates.mjs`), and what its date and time fields read from Astryx's own
 * parsers there (`typed-dates.mjs`, `typed-times.mjs`), samples going to
 * `parity/intl-dates.json`. What its Markdown parser makes of a range of
 * sources goes to `parity/markdown.json` (`markdown.mjs`), and where Chrome
 * breaks lines to `parity/line-breaks.json` (`line-breaks.mjs`). The Rust
 * side (`cargo xtask tokens`) turns the JSON into typed, `const`-built
 * Rust. Component contracts (`contracts.mjs`) go to `parity/contracts.json`.
 *
 * With `--theme`, exports one theme of an app's own instead (`custom.mjs`),
 * for `cargo xtask theme`. What has no Rust form fails the export of a
 * published theme; a custom theme goes without it, with a warning.
 *
 * Usage: node export.mjs [--out <file>] [--check]
 *        node export.mjs --theme <file>[#export] --out <file>
 */

import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {renderToStaticMarkup} from 'react-dom/server';
import {
  checkFamilyIsStatic,
  CssValueError,
  toColor,
  toLeading,
  toPoints,
  toShadow,
  toWeight,
  valueForMode,
} from './vendor/css-values.mjs';
import {contracts} from './contracts.mjs';
import {loadTheme} from './custom.mjs';
import {exportDates} from './dates.mjs';
import {lineBreaks} from './line-breaks.mjs';
import {characterReferences, markdownSamples} from './markdown.mjs';
import {scaleSamples} from './scales.mjs';
import {exportTypedDates} from './typed-dates.mjs';
import {exportTypedTimes} from './typed-times.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO = path.resolve(HERE, '..', '..');
const DEFAULT_OUT = path.join(REPO, 'crates', 'asterism-tokens', 'data', 'tokens.json');
const CONTRACTS_OUT = path.join(REPO, 'parity', 'contracts.json');
const DATE_SAMPLES_OUT = path.join(REPO, 'parity', 'intl-dates.json');
const SCALES_OUT = path.join(REPO, 'parity', 'scales.json');
const MARKDOWN_OUT = path.join(REPO, 'parity', 'markdown.json');
const LINE_BREAKS_OUT = path.join(REPO, 'parity', 'line-breaks.json');
const REFERENCES_OUT = path.join(REPO, 'crates', 'gpui-asterism', 'src', 'components', 'markdown', 'references.txt');

// Core's defaults first, then every theme package this exporter depends
// on, sorted: the workspace catalog (tools/pnpm-workspace.yaml) is the one
// list of themes.
const THEME_PREFIX = '@astryxdesign/theme-';
const THEME_PACKAGES = Object.keys(
  JSON.parse(fs.readFileSync(path.join(HERE, 'package.json'), 'utf8')).dependencies,
)
  .filter(name => name.startsWith(THEME_PREFIX))
  .map(name => name.slice(THEME_PREFIX.length))
  .sort();

// The token groups Rust keeps. Breakpoints, layout and focus style keywords
// stay out until a component needs them.
const KEEP =
  /^--(color-|spacing-|radius-|size-element-|border-width$|focus-outline-(width|offset|color)$|font-size-|font-weight-|font-family-|text-[a-z0-9-]+-(size|weight|leading)$|shadow-|duration-|ease-)/;

// Read from node_modules directly: Astryx's `exports` map hides package.json.
function packageVersion(name) {
  return JSON.parse(
    fs.readFileSync(path.join(HERE, 'node_modules', name, 'package.json'), 'utf8'),
  ).version;
}

function toFamilies(value) {
  checkFamilyIsStatic(value);
  const families = [];
  const re = /\s*("([^"]*)"|'([^']*)'|([^,]+?))\s*(,|$)/gy;
  const v = value.trim();
  let m;
  while (re.lastIndex < v.length && (m = re.exec(v))) {
    const name = (m[2] ?? m[3] ?? m[4] ?? '').trim();
    if (!name) throw new CssValueError('a font family is a list of names');
    families.push(name);
    if (m[5] === '') break;
  }
  if (!families.length) throw new CssValueError('a font family is a list of names');
  return families;
}

function toDuration(value) {
  const m = /^\s*([+-]?(?:\d+\.?\d*|\.\d+))(ms|s)\s*$/i.exec(value);
  if (!m) throw new CssValueError(`"${value}" is not a duration`);
  return Number(m[1]) * (m[2].toLowerCase() === 's' ? 1000 : 1);
}

const NAMED_EASINGS = {
  linear: [0, 0, 1, 1],
  ease: [0.25, 0.1, 0.25, 1],
  'ease-in': [0.42, 0, 1, 1],
  'ease-out': [0, 0, 0.58, 1],
  'ease-in-out': [0.42, 0, 0.58, 1],
};

function toEasing(value) {
  const v = value.trim().toLowerCase();
  if (v in NAMED_EASINGS) return NAMED_EASINGS[v];
  const m = /^cubic-bezier\(([^)]*)\)$/.exec(v);
  const parts = m?.[1].split(',').map(p => Number(p.trim()));
  if (!parts || parts.length !== 4 || parts.some(Number.isNaN)) {
    throw new CssValueError(`"${value}" is not a cubic-bezier easing`);
  }
  return parts;
}

// GPUI paints in sRGB. Astryx emits Display P3 only for colors outside sRGB;
// those clip per channel, as browsers on sRGB displays draw them.
const P3_TO_XYZ = [
  [0.4865709486482162, 0.26566769316909306, 0.1982172852343625],
  [0.2289745640697488, 0.6917385218365064, 0.079286914093745],
  [0, 0.04511338185890264, 1.043944368900976],
];
const XYZ_TO_SRGB = [
  [3.2409699419045226, -1.537383177570094, -0.4986107602930034],
  [-0.9692436362808796, 1.8759675015077202, 0.04155505740717559],
  [0.05563007969699366, -0.20397695888897652, 1.0569715142428786],
];
const mul = (m, v) => m.map(row => row.reduce((s, x, i) => s + x * v[i], 0));
const toLinear = c =>
  Math.abs(c) <= 0.04045 ? c / 12.92 : Math.sign(c) * ((Math.abs(c) + 0.055) / 1.055) ** 2.4;
const fromLinear = c =>
  Math.abs(c) <= 0.0031308 ? c * 12.92 : Math.sign(c) * (1.055 * Math.abs(c) ** (1 / 2.4) - 0.055);
const hexByte = c =>
  Math.round(Math.min(1, Math.max(0, c)) * 255)
    .toString(16)
    .padStart(2, '0')
    .toUpperCase();

function srgbHex(color, notes) {
  if (color.startsWith('#')) return color;
  const hex = color.split('#')[1];
  const [r, g, b, a] = [0, 2, 4, 6].map(i => parseInt(hex.slice(i, i + 2), 16) / 255);
  const srgb = mul(XYZ_TO_SRGB, mul(P3_TO_XYZ, [r, g, b].map(toLinear))).map(fromLinear);
  notes.push('outside sRGB; clipped for GPUI');
  return `#${srgb.map(hexByte).join('')}${hexByte(a)}`;
}

const isWeight = token => /^--font-weight-|-weight$/.test(token);
const isLeading = token => token.endsWith('-leading');

function convert(token, value, typedSoFar, notes) {
  if (token.startsWith('--color-') || token === '--focus-outline-color') {
    return {kind: 'color', value: srgbHex(toColor(value, notes), notes)};
  }
  if (token.startsWith('--shadow-')) {
    const layers = toShadow(value, notes).map(l => ({
      ...l,
      color: srgbHex(l.color, notes),
    }));
    return {kind: 'shadow', value: layers};
  }
  if (token.startsWith('--font-family-')) return {kind: 'families', value: toFamilies(value)};
  if (token.startsWith('--duration-')) return {kind: 'duration', value: toDuration(value)};
  if (token.startsWith('--ease-')) return {kind: 'easing', value: toEasing(value)};
  if (isWeight(token)) return {kind: 'weight', value: toWeight(value, notes)};
  if (isLeading(token)) {
    const size = typedSoFar[token.replace(/-leading$/, '-size')]?.value;
    return {kind: 'leading', value: toLeading(value, size, notes)};
  }
  return {
    kind: 'length',
    value: toPoints(value, notes, {borderWidth: token === '--border-width'}),
  };
}

// Theme restyling of single components (`theme.components`), for every
// target a theme restyles, so that porting a component needs no export
// change. Each becomes rules in the order Astryx's `generateThemeRules`
// writes them: a style key's own declarations, then its pseudo-class blocks,
// with a color mode's `@light`/`@dark` block folded into that mode. A
// declaration with no Rust form (see PROPERTY_KINDS) is left out with a
// warning; the parity check, which runs in every theme, shows when a ported
// component misses one.
const PROPERTY_KINDS = {
  backgroundColor: 'color',
  color: 'color',
  borderColor: 'color',
  borderWidth: 'borderWidth',
  borderStyle: 'keyword',
  borderRadius: 'lengths',
  padding: 'lengths',
  paddingBlock: 'lengths',
  paddingInline: 'lengths',
  height: 'length',
  fontFamily: 'families',
  fontSize: 'length',
  fontWeight: 'weight',
  lineHeight: 'leading',
  boxShadow: 'shadow',
};
const STATES = new Set([':hover', ':active', ':focus-visible']);
// Rules guarded against an InputGroup ancestor apply unconditionally while
// InputGroup is not ported; components gate hover on disabled/readonly.
const STATE_ALIASES = new Map([
  [':not(.astryx-input-group *)', null],
  [':hover:not([data-disabled], [data-readonly], .astryx-input-group *)', ':hover'],
  [':hover:not(:has(> :is(:disabled, [aria-disabled="true"])))', ':hover'],
]);
// The ancestors a ported component knows it is in, as a condition of its own:
// a ChatSendButton reads its composer's context.
const ANCESTORS = new Map([[':where(.astryx-chat-composer *)', ['within', 'chat-composer']]]);

const kebab = s => (s.startsWith('--') ? s : s.replace(/[A-Z]/g, c => `-${c.toLowerCase()}`));

function resolveVars(value, tokens) {
  let out = value;
  for (let i = 0; /var\(/.test(out); i++) {
    if (i > 16) throw new CssValueError('var() references nest too deep');
    out = out.replace(/var\(\s*(--[\w-]+)\s*(?:,\s*([^()]*))?\)/g, (_, name, fallback) => {
      if (name in tokens) return tokens[name];
      if (fallback !== undefined) return fallback;
      throw new CssValueError(`${name} is not a theme token`);
    });
  }
  return out;
}

/**
 * The exported token `value` is in `mode`, when it is nothing but a reference
 * to one, with its alpha multiplied by `alpha` (`color-mix()` with
 * `transparent`). `raw` holds what other tokens, a theme's local ones among
 * them, are declared as: a reference to one Rust leaves out is followed to
 * the one it stands for.
 */
function referenceOf(value, mode, raw, exported) {
  let alpha = 1;
  let v = String(value);
  for (let depth = 0; depth < 16; depth++) {
    v = valueForMode(v, mode).trim();
    const mix = /^color-mix\(\s*in srgb\s*,\s*(var\(\s*--[\w-]+\s*\))\s+([\d.]+)%\s*,\s*transparent\s*\)$/i.exec(v);
    if (mix) alpha *= Number(mix[2]) / 100;
    const token = /^var\(\s*(--[\w-]+)\s*\)$/.exec(mix ? mix[1] : v)?.[1];
    if (token === undefined) return undefined;
    if (token in exported) return {token, alpha};
    if (!(token in raw)) return undefined;
    v = raw[token];
  }
  return undefined;
}

/** What every token of a theme is declared as, references unresolved. */
const declaredTokens = (theme, defaults) => ({...defaults, ...theme?.localTokens, ...theme?.tokens});

/**
 * The tokens declared as a reference to another, so that a theme derived
 * from this one at runtime can resolve them again.
 */
function tokenLinks(declared, mode, typed) {
  const links = {};
  for (const token of Object.keys(typed)) {
    const link = declared[token] === undefined ? undefined : referenceOf(declared[token], mode, declared, typed);
    if (!link || link.token === token) continue;
    // Core computes the status colors a theme leaves out from its surfaces,
    // whatever their defaults refer to.
    if (link.alpha === 1 && JSON.stringify(typed[link.token].value) !== JSON.stringify(typed[token].value)) continue;
    links[token] = link;
  }
  return links;
}

/**
 * The status colors, and those they are computed from (core's
 * `statusRoleDerivation.ts`), that a theme sets itself.
 */
const AUTHORED = /^--color-((on-|text-)?(info|success|warning|error)(-muted)?|background-(surface|card)|on-(dark|light))$/;
const authoredTokens = (theme, typed) =>
  Object.keys(typed).filter(token => AUTHORED.test(token) && theme?.tokens[token] !== undefined);

function toComponentColor(value, notes) {
  const v = value.trim();
  if (/^currentcolor$/i.test(v)) return {kind: 'currentColor', value: 1};
  const mix = /^color-mix\(\s*in srgb\s*,\s*currentcolor\s+([\d.]+)%\s*,\s*transparent\s*\)$/i.exec(v);
  if (mix) return {kind: 'currentColor', value: Number(mix[1]) / 100};
  return {kind: 'color', value: srgbHex(toColor(v, notes), notes)};
}

function convertDeclaration(prop, raw, block, tokens, mode, notes) {
  const value = valueForMode(resolveVars(String(raw), tokens), mode);
  if (prop.startsWith('--color-')) {
    // Rust replaces the token inside the component, before any text color is
    // known (`ComponentStyle::scoped_tokens`).
    if (!(prop in tokens)) throw new CssValueError(`${prop} is not a color token`);
    const color = toComponentColor(value, notes);
    if (color.kind !== 'color') throw new CssValueError('a scoped token cannot follow currentColor');
    return color;
  }
  switch (PROPERTY_KINDS[prop]) {
    case 'color':
      return toComponentColor(value, notes);
    case 'length': {
      // A height written `max(<length>, 1lh)` keeps a box at least one line of
      // its own text tall. That line is the component's, so the component
      // applies the floor and the rule carries the length.
      const floor = /^max\(\s*(.+?)\s*,\s*1lh\s*\)$/s.exec(value.trim());
      if (floor) notes.push('1lh floor applied by the component from its own line height');
      return {kind: 'length', value: toPoints(floor ? floor[1] : value, notes)};
    }
    case 'borderWidth':
      return {kind: 'length', value: toPoints(value, notes, {borderWidth: true})};
    case 'lengths':
      return {kind: 'lengths', value: value.trim().split(/\s+/).map(v => toPoints(v, notes))};
    case 'keyword':
      return {kind: 'keyword', value: value.trim()};
    case 'families':
      return {kind: 'families', value: toFamilies(value)};
    case 'shadow': {
      const layers = value.trim() === 'none' ? [] : toShadow(value, notes);
      return {kind: 'shadow', value: layers.map(l => ({...l, color: srgbHex(l.color, notes)}))};
    }
    case 'weight':
      return {kind: 'number', value: toWeight(value, notes)};
    case 'leading': {
      const size = block.fontSize === undefined
        ? undefined
        : toPoints(valueForMode(resolveVars(String(block.fontSize), tokens), mode), notes);
      return {kind: 'number', value: toLeading(value, size, notes)};
    }
    default:
      throw new Error(`${prop} has no Rust form; add it to PROPERTY_KINDS`);
  }
}

function parseKey(key, where) {
  if (key === 'base') return [];
  // As Astryx's parseStyleKey: a part without a value, such as `selected`,
  // matches the prop set to its own name.
  return key.split('+').map(part => {
    const at = part.indexOf(':');
    if (at === -1) return [part, part];
    return [part.slice(0, at), part.slice(at + 1)];
  });
}

/**
 * The token a declaration's value refers to, for Rust to read when it draws.
 * The value stays the reference: one the token does not match, such as a
 * line height in pixels divided by the rule's own font size, stays a value.
 */
function declarationReference(raw, {kind, value}, mode, declared, typed) {
  const reference = referenceOf(raw, mode, declared, typed);
  if (!reference) return {};
  const {token, alpha} = reference;
  if (alpha !== 1) return kind === 'color' ? {token, alpha} : {};
  const single = kind === 'lengths' && value.length === 1 ? value[0] : value;
  return JSON.stringify(typed[token].value) === JSON.stringify(single) ? {token} : {};
}

function componentRules(theme, mode, tokens, warnings, unsupported, declared, typed) {
  const rules = [];
  const components = Object.keys(theme?.components ?? {}).sort();
  for (const component of components) {
    for (const [key, styles] of Object.entries(theme.components[component])) {
      const where = `${theme.name} ${mode}: components.${component}[${JSON.stringify(key)}]`;
      const when = parseKey(key, where);
      const modeBlock = styles[`@${mode}`] ?? {};
      const blocks = [[null, {...styles, ...modeBlock}, when]];
      for (const source of [styles, modeBlock]) {
        for (const [prop, value] of Object.entries(source)) {
          if (prop.startsWith(':')) {
            if (STATES.has(prop)) {
              blocks.push([prop, value, when]);
            } else if (STATE_ALIASES.has(prop)) {
              blocks.push([STATE_ALIASES.get(prop), value, when]);
            } else if (ANCESTORS.has(prop)) {
              blocks.push([null, value, [...when, ANCESTORS.get(prop)]]);
            } else if (/\s/.test(prop)) {
              // A rule for the component inside some ancestor (a colored
              // card): components here do not see their ancestors.
              warnings.push(`${where}: rule under an ancestor selector not exported: ${prop.slice(0, 80)}…`);
            } else {
              warnings.push(`${where}: state ${prop} not exported`);
            }
          } else if (typeof value === 'object' && value !== null && prop !== '@light' && prop !== '@dark') {
            unsupported(`${where}: ${prop} is not a CSS value, a state or a mode`);
          }
        }
      }
      for (const [state, block, conditions] of blocks) {
        const declarations = [];
        for (const [prop, raw] of Object.entries(block)) {
          if (raw === undefined || raw === null || typeof raw === 'object') continue;
          if (!prop.startsWith('--color-') && !(prop in PROPERTY_KINDS)) {
            warnings.push(`${where} ${state ?? ''} ${prop}: no Rust form; not exported`);
            continue;
          }
          const notes = [];
          try {
            const converted = convertDeclaration(prop, raw, block, tokens, mode, notes);
            const reference = declarationReference(raw, converted, mode, declared, typed);
            declarations.push({property: kebab(prop), ...converted, ...reference});
          } catch (error) {
            if (!(error instanceof CssValueError)) throw error;
            unsupported(`${where} ${state ?? ''} ${prop} = ${raw}: ${error.message}`);
            continue;
          }
          for (const note of new Set(notes)) warnings.push(`${where} ${prop}: ${note}`);
        }
        if (declarations.length) rules.push({component, when: conditions, state, declarations});
      }
    }
  }
  return rules;
}
// The icons components draw (`getIcon`), as SVG path data on a square view
// box with one paint. A theme's icon registry swaps in another icon library
// (Lucide in every published theme), so the shapes come from rendering the
// icon each theme resolves. An icon this cannot express fails the export.
const ICONS = ['success', 'error', 'warning', 'info', 'close', 'chevronDown', 'chevronLeft', 'chevronRight', 'chevronsLeft', 'chevronsRight', 'numberInput:stepperDown', 'check', 'search', 'arrowUp', 'arrowDown', 'arrowsUpDown', 'funnel', 'externalLink', 'moreHorizontal', 'menu', 'drag', 'copy', 'calendar', 'clock', 'checkDouble', 'wrench', 'stop', 'upload'];

function svgTags(markup) {
  return [...markup.matchAll(/<(\w+)((?:\s+[\w:-]+="[^"]*")*)\s*\/?>/g)].map(([, tag, attrs]) => [
    tag,
    Object.fromEntries([...attrs.matchAll(/([\w:-]+)="([^"]*)"/g)].map(m => [m[1], m[2]])),
  ]);
}

function exportIcon(markup, where) {
  const [[root, svg] = [], ...shapes] = svgTags(markup);
  if (root !== 'svg') throw new Error(`${where}: not an <svg>`);
  const box = (svg.viewBox ?? '').trim().split(/[\s,]+/).map(Number);
  if (box.length !== 4 || box[0] !== 0 || box[1] !== 0 || box[2] !== box[3]) {
    throw new Error(`${where}: view box ${svg.viewBox} is not a square at the origin`);
  }
  const fill = svg.fill ?? 'black';
  const stroke = svg.stroke ?? 'none';
  const current = v => /^currentcolor$/i.test(v);
  let paint;
  if (current(fill) && stroke === 'none') {
    paint = {kind: 'fill', evenOdd: false};
  } else if (fill === 'none' && current(stroke)) {
    paint = {
      kind: 'stroke',
      width: Number(svg['stroke-width'] ?? 1),
      cap: svg['stroke-linecap'] ?? 'butt',
      join: svg['stroke-linejoin'] ?? 'miter',
    };
  } else {
    throw new Error(`${where}: fill ${fill} with stroke ${stroke}; an icon is filled or stroked with currentColor`);
  }
  const fillRules = new Set();
  const paths = shapes.map(([tag, attrs]) => {
    // `clip-rule` only applies inside a <clipPath>.
    const {d, cx, cy, r, x, y, width, height, rx, ry, 'fill-rule': fillRule, 'clip-rule': _clipRule, ...rest} = attrs;
    if (Object.keys(rest).length) throw new Error(`${where}: <${tag}> sets ${Object.keys(rest).join(', ')}`);
    fillRules.add(fillRule ?? svg['fill-rule'] ?? 'nonzero');
    if (tag === 'path') return d;
    if (tag === 'circle') {
      const [x, y, radius] = [cx, cy, r].map(Number);
      return `M${x - radius} ${y}a${radius} ${radius} 0 1 0 ${2 * radius} 0a${radius} ${radius} 0 1 0 ${-2 * radius} 0z`;
    }
    if (tag === 'rect') {
      // SVG's rule: a missing radius takes the other's, and each is at most
      // half the side it rounds.
      const [left, top, w, h] = [x ?? 0, y ?? 0, width, height].map(Number);
      const [rX, rY] = [Number(rx ?? ry ?? 0), Number(ry ?? rx ?? 0)];
      const [a, b] = [Math.min(rX, w / 2), Math.min(rY, h / 2)];
      if (!a || !b) return `M${left} ${top}h${w}v${h}h${-w}z`;
      const arc = (dx, dy) => `a${a} ${b} 0 0 1 ${dx} ${dy}`;
      return (
        `M${left + a} ${top}h${w - 2 * a}${arc(a, b)}v${h - 2 * b}${arc(-a, b)}` +
        `h${-(w - 2 * a)}${arc(-a, -b)}v${-(h - 2 * b)}${arc(a, -b)}z`
      );
    }
    throw new Error(`${where}: <${tag}> is not a path, circle or rect`);
  });
  if (fillRules.size > 1) throw new Error(`${where}: paths use different fill rules`);
  if (paint.kind === 'fill') paint.evenOdd = fillRules.has('evenodd');
  return {viewBox: box[2], paint, paths};
}

function exportIcons(getIcon, theme, unsupported) {
  return Object.fromEntries(
    ICONS.map(name => {
      const where = `${theme?.name ?? 'astryx'}: icon ${name}`;
      try {
        return [name, exportIcon(renderToStaticMarkup(getIcon(name, theme)), where)];
      } catch (error) {
        unsupported(error.message, "core's icon used instead");
        return [name, exportIcon(renderToStaticMarkup(getIcon(name, null)), where)];
      }
    }),
  );
}
// Content on an inverted surface (Astryx's `MediaTheme`): `color-scheme`
// flips every light-dark() token to the surface's side, then a defined
// theme's on-media overrides (`onDark`/`onLight`, merged over core's
// defaults) apply. Core's own theme is no defined theme and generates no
// overrides: its surfaces only flip. A custom property's var() resolves where
// it is declared, so an override reads the other overrides while inherited
// tokens keep their values.
function resolveMedia(theme, side, raw, typed, unsupported) {
  const where = `${theme?.name ?? 'astryx'} on ${side}`;
  const onMedia = theme?.[side === 'dark' ? '__onDark' : '__onLight'];
  if (onMedia?.components && Object.keys(onMedia.components).length) {
    unsupported(`${where}: on-media component overrides have no Rust form`);
  }
  const overrides = Object.fromEntries(
    Object.entries(onMedia?.tokens ?? {}).filter(([token]) => token.startsWith('--')),
  );
  const merged = {...raw, ...overrides};
  const inline = (value, seen) =>
    value.replace(/var\(\s*(--[\w-]+)\s*\)/g, (_, name) => {
      if (seen.has(name) || !(name in merged)) throw new Error(`${where}: cannot resolve var(${name})`);
      return inline(merged[name], new Set([...seen, name]));
    });
  // Only what differs from the side's mode is written out.
  const tokens = {};
  const media = {...raw};
  for (const [token, value] of Object.entries(overrides)) {
    media[token] = valueForMode(inline(value, new Set([token])), side);
    if (!(token in typed)) {
      unsupported(`${where}: ${token} is not an exported token`);
      continue;
    }
    try {
      tokens[token] = convert(token, media[token], {...typed, ...tokens}, []);
    } catch (error) {
      throw new Error(`${where}: ${token} = ${media[token]}: ${error.message}`);
    }
  }
  return {
    tokens: Object.fromEntries(Object.entries(tokens).sort(([a], [b]) => a.localeCompare(b, 'en'))),
    raw: media,
    declared: overrides,
  };
}
function resolveMode(resolveThemeTokens, theme, mode, warnings) {
  const resolved = resolveThemeTokens(theme, {mode});
  const defaults = resolveThemeTokens(null, {mode});
  const out = {};
  const entries = Object.entries(resolved)
    .filter(([token, value]) => token in defaults && KEEP.test(token) && typeof value === 'string')
    // A length line height divides by its style's size, so sizes go first.
    .sort(([a], [b]) => Number(isLeading(a)) - Number(isLeading(b)) || a.localeCompare(b, 'en'));
  for (const [token, raw] of entries) {
    const where = `${theme?.name ?? 'astryx'} ${mode}: ${token} = ${raw}`;
    const notes = [];
    let typed;
    try {
      typed = convert(token, valueForMode(raw, mode), out, notes);
    } catch (error) {
      if (!(error instanceof CssValueError)) throw error;
      const fallback = error.hasNoStaticForm ? defaults[token] : undefined;
      if (fallback === undefined) throw new Error(`${where}: ${error.message}`);
      notes.length = 0;
      typed = convert(token, valueForMode(fallback, mode), out, notes);
      notes.push(`${error.message}; core's default ${fallback} used instead`);
    }
    for (const note of new Set(notes)) warnings.push(`${where}: ${note}`);
    out[token] = typed;
  }
  return Object.fromEntries(Object.entries(out).sort(([a], [b]) => a.localeCompare(b, 'en')));
}

// Every value of the theme in one mode as CSS, its local tokens included:
// core leaves those out of its result, but component rules read them.
function rawTokens(resolveThemeTokens, theme, mode) {
  const local = theme?.localTokens ?? {};
  const all = Object.keys(local).length
    ? resolveThemeTokens({...theme, tokens: {...local, ...theme.tokens}, localTokens: undefined}, {mode})
    : {};
  const resolved = {
    ...Object.fromEntries(Object.keys(local).map(token => [token, all[token]])),
    ...resolveThemeTokens(theme, {mode}),
  };
  return Object.fromEntries(
    Object.entries(resolved)
      .filter(([, v]) => typeof v === 'string')
      .map(([k, v]) => [k, valueForMode(v, mode)]),
  );
}

/**
 * One theme as the Rust generator reads it. `unsupported` takes a message
 * for each part of it with no Rust form, and what is done about it unless
 * it is left out; it throws or lets it go.
 */
function exportTheme({name, theme, package: pkg, version}, {resolveThemeTokens, tokenDefaults, getIcon}, warnings, unsupported) {
  const core = resolveThemeTokens(null, {mode: 'light'});
  for (const token of Object.keys(theme?.tokens ?? {})) {
    // `defineTheme` keeps values of its own under `--_astryx`.
    if (!(token in core) && !token.startsWith('--_')) unsupported(`${name}: ${token} is not an Astryx token`);
  }
  const light = resolveMode(resolveThemeTokens, theme, 'light', warnings);
  const dark = resolveMode(resolveThemeTokens, theme, 'dark', warnings);
  for (const token of new Set([...Object.keys(light), ...Object.keys(dark)])) {
    if (!(token in light) || !(token in dark)) {
      throw new Error(`${name}: ${token} is missing in ${token in light ? 'dark' : 'light'}`);
    }
  }
  const components = {};
  const media = {};
  const links = {authored: authoredTokens(theme, light)};
  const declared = declaredTokens(theme, tokenDefaults);
  for (const [mode, typed] of [['light', light], ['dark', dark]]) {
    const raw = rawTokens(resolveThemeTokens, theme, mode);
    components[mode] = componentRules(theme, mode, raw, warnings, unsupported, declared, typed);
    links[mode] = tokenLinks(declared, mode, typed);
    const surface = mode === 'dark' ? 'onDark' : 'onLight';
    const resolved = resolveMedia(theme, mode, raw, typed, unsupported);
    media[surface] = resolved.tokens;
    const onMedia = {...declared, ...resolved.declared};
    // `null` for an override that is a value of its own.
    links[surface] = Object.fromEntries(
      Object.keys(resolved.tokens).map(token => [token, referenceOf(onMedia[token], mode, onMedia, typed) ?? null]),
    );
    // The mode's warnings already cover these rules; rules the surface
    // leaves as they are in its mode are not written twice.
    const rules = componentRules(theme, mode, resolved.raw, [], () => {}, onMedia, {...typed, ...resolved.tokens});
    if (JSON.stringify(rules) !== JSON.stringify(components[mode])) components[surface] = rules;
  }
  const icons = exportIcons(getIcon, theme, unsupported);
  return {name, package: pkg, version, icons, light, dark, onDark: media.onDark, onLight: media.onLight, links, components};
}

/** `--theme`: one theme of an app's own, without the catalog around it. */
async function exportCustomTheme(source, out, core) {
  const theme = await loadTheme(source);
  const version = packageVersion('@astryxdesign/core');
  const warnings = [];
  const unsupported = (message, outcome = 'not exported') => warnings.push(`${message}; ${outcome}`);
  const custom = {name: theme.name, theme, package: path.basename(source.split('#')[0]), version};
  const exported = exportTheme(custom, core, warnings, unsupported);
  for (const [field, what] of [['componentIcons', 'component icon slots'], ['indicators', 'indicators']]) {
    if (Object.keys(theme[field] ?? {}).length) unsupported(`${theme.name}: ${what} have no Rust form`);
  }
  // What the published themes warn about too comes from the one it extends.
  const inherited = new Set(JSON.parse(fs.readFileSync(DEFAULT_OUT, 'utf8')).warnings.map(warningMessage));
  printWarnings(warnings.filter(warning => !inherited.has(warningMessage(warning))));
  fs.writeFileSync(out, JSON.stringify({astryx: version, theme: exported}));
}

async function main(argv) {
  const outAt = argv.indexOf('--out');
  const out = outAt === -1 ? DEFAULT_OUT : path.resolve(argv[outAt + 1]);
  const check = argv.includes('--check');

  const core = await import('@astryxdesign/core/theme');
  // Resolves `theme.tokens`, as the web's CSS does. Core's resolver then
  // applies `__inputTokens` over them, and those a theme inherits through
  // `extends` undo what its own `color`, `radius` and other scales generate.
  const resolveThemeTokens = (theme, options) =>
    core.resolveThemeTokens(theme && {...theme, __inputTokens: undefined}, options);
  const {getIcon} = await import('@astryxdesign/core');
  const themeAt = argv.indexOf('--theme');
  if (themeAt !== -1) return exportCustomTheme(argv[themeAt + 1], out, {resolveThemeTokens, tokenDefaults: core.tokenDefaults, getIcon});

  const coreVersion = packageVersion('@astryxdesign/core');
  const sources = [{name: 'astryx', theme: null, package: '@astryxdesign/core'}];
  for (const dir of THEME_PACKAGES) {
    const pkg = `${THEME_PREFIX}${dir}`;
    const module = await import(pkg);
    const theme = module[`${dir}Theme`];
    if (!theme) throw new Error(`${pkg} does not export ${dir}Theme`);
    sources.push({name: theme.name, theme, package: pkg});
  }

  const warnings = [];
  const unsupported = message => {
    throw new Error(message);
  };
  const themes = sources.map(source =>
    exportTheme({...source, version: packageVersion(source.package)}, {resolveThemeTokens, tokenDefaults: core.tokenDefaults, getIcon}, warnings, unsupported),
  );

  const reference = Object.keys(themes[0].light).join();
  for (const theme of themes) {
    if (Object.keys(theme.light).join() !== reference) {
      throw new Error(`${theme.name} does not resolve the same token names as core`);
    }
  }

  const scales = scaleSamples({
    defineTheme: core.defineTheme,
    themes: Object.fromEntries(sources.map(({name, theme}) => [name, theme])),
    // What a sample cannot export, its base theme already warned about.
    exported: theme =>
      exportTheme({name: theme?.name ?? 'astryx', theme}, {resolveThemeTokens, tokenDefaults: core.tokenDefaults, getIcon}, [], unsupported),
  });

  // `properties` is what a rule can set besides scoped color tokens: Rust
  // generates its `Property` enum from it.
  const properties = Object.keys(PROPERTY_KINDS).map(kebab).sort();
  const messages = exportMessages(path.join(HERE, 'node_modules', '@astryxdesign', 'core'));
  // English and each translated catalog's locale, as Astryx resolves them.
  const dateLocales = ['en', ...Object.keys(messages.locales).filter(tag => tag !== 'pseudo')];
  const {dates, samples} = await exportDates(dateLocales);
  const typed = await exportTypedDates(dateLocales);
  const times = await exportTypedTimes(dateLocales);
  for (const locale of dateLocales) {
    dates[locale].typed = typed.lexicons[locale];
    dates[locale].time = times.lexicons[locale];
  }
  samples.typed = typed.samples;
  samples.times = times.samples;
  const json = `${JSON.stringify({astryx: coreVersion, properties, themes, messages, dates, warnings}, null, 2)}\n`;
  // One sample per line, so a Chrome update's changes read in a diff.
  const sampleLines = rows => rows.map(row => `  ${JSON.stringify(row)}`).join(',\n');
  const samplesJson = `{${Object.entries(samples).map(([name, rows]) => `"${name}": [\n${sampleLines(rows)}\n]`).join(', ')}}\n`;
  const corePath = path.join(HERE, 'node_modules', '@astryxdesign', 'core');
  const components = await contracts(corePath);
  const markdown = markdownSamples();
  const references = characterReferences(corePath);
  const breaks = await lineBreaks();
  const contractsJson = `${JSON.stringify({astryx: coreVersion, components}, null, 1)}\n`;
  const outputs = [
    [out, json, `${themes.length} themes, ${Object.keys(themes[0].light).length} tokens each, ${warnings.length} warnings`],
    [CONTRACTS_OUT, contractsJson, `${Object.keys(components).length} component contracts`],
    [DATE_SAMPLES_OUT, samplesJson, `${Object.values(samples).flat().length} Intl date samples`],
    [SCALES_OUT, `[\n${sampleLines(scales)}\n]\n`, `${scales.length} derived themes`],
    [MARKDOWN_OUT, `[\n${sampleLines(markdown)}\n]\n`, `${markdown.length} Markdown samples`],
    [LINE_BREAKS_OUT, `${JSON.stringify(breaks, null, 1)}\n`, `line breaks after ${Object.keys(breaks.a).length} characters`],
    [REFERENCES_OUT, `${references.join('\n')}\n`, `${references.length} character references`],
  ];
  printWarnings(warnings);
  for (const [file, content, summary] of outputs) {
    const name = path.relative(REPO, file);
    if (check) {
      const current = fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : '';
      if (current !== content) {
        console.error(`${name} is out of date; run \`cargo xtask export-tokens\``);
        process.exitCode = 1;
      } else {
        console.log(`${name} is up to date`);
      }
    } else {
      fs.mkdirSync(path.dirname(file), {recursive: true});
      fs.writeFileSync(file, content);
      console.log(`wrote ${name}: ${summary}`);
    }
  }
}

/**
 * Astryx's English messages (`locales/en.json`, ICU MessageFormat), and
 * the keys each component names: core generates one English map per
 * component module under `src/i18n/generated-english/<Component>/`, so a
 * component's keys are those its maps list. The shared hooks' maps share
 * one folder; each hook is listed on its own, as `hooks/<hook>`. Rust
 * keeps the English of the components and hooks it ports. `locales` holds
 * each translated catalog (`locales/<tag>.json`, the pseudo locale
 * included), without the messages it leaves as the English.
 */
function exportMessages(core) {
  const catalog = JSON.parse(fs.readFileSync(path.join(core, 'locales', 'en.json'), 'utf8'));
  const english = Object.fromEntries(
    Object.entries(catalog)
      .map(([key, entry]) => [key, entry.defaultMessage])
      .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)),
  );
  const dir = path.join(core, 'src', 'i18n', 'generated-english');
  const components = {};
  for (const component of fs.readdirSync(dir).sort()) {
    const folder = path.join(dir, component);
    if (!fs.statSync(folder).isDirectory()) continue;
    for (const file of fs.readdirSync(folder, {recursive: true}).filter(f => f.endsWith('.generated.ts'))) {
      const name = component === 'hooks' ? `hooks/${path.basename(file, '.generated.ts')}` : component;
      const keys = new Set(components[name] ?? []);
      const source = fs.readFileSync(path.join(folder, file), 'utf8');
      for (const [, key] of source.matchAll(/^\s*"(@astryx\.[^"]+)":/gm)) {
        if (!(key in english)) throw new Error(`${component}/${file}: ${key} is not in locales/en.json`);
        keys.add(key);
      }
      components[name] = [...keys].sort();
    }
  }
  const locales = {};
  for (const file of fs.readdirSync(path.join(core, 'locales')).sort()) {
    const tag = path.basename(file, '.json');
    if (!file.endsWith('.json') || tag === 'en') continue;
    const entries = JSON.parse(fs.readFileSync(path.join(core, 'locales', file), 'utf8'));
    const messages = {};
    for (const key of Object.keys(entries).sort()) {
      if (!(key in english)) throw new Error(`locales/${file}: ${key} is not in locales/en.json`);
      const message = entries[key].defaultMessage;
      if (message !== english[key]) messages[key] = message;
    }
    locales[tag] = messages;
  }
  return {english, components, locales};
}

// Each warning starts with its theme and mode ("butter light: ..."); the
// same rule usually warns in several, so each message prints once.
const warningMessage = warning => warning.slice(warning.indexOf(': ') + 2);

function printWarnings(warnings) {
  const where = new Map();
  for (const warning of warnings) {
    const message = warningMessage(warning);
    if (!where.has(message)) where.set(message, new Set());
    where.get(message).add(warning.slice(0, warning.indexOf(': ')));
  }
  for (const [message, places] of where) {
    console.error(`warning: ${message} (${[...places].join(', ')})`);
  }
}

try {
  await main(process.argv.slice(2));
} catch (error) {
  console.error(`error: ${error.message}`);
  process.exitCode = 1;
}
