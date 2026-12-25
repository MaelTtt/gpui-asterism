// Renders components' parity cases with the real Astryx web package in
// headless Chrome and writes, per theme and mode, what each case paints
// (web.json) and a screenshot of it: web-<case>.png, or for the cases at
// rest, part of one of their page (web-page-<n>.png).
//
// Usage: node run.mjs --out <dir> [--browsers <n>] <component>=<theme:mode,...> ...
// Reads <dir>/<component>/cases.json and writes <dir>/<component>/<theme>-<mode>,
// web.json last: a theme and mode without one failed.
// Chrome is the pinned build in chrome.mjs, downloaded on first use; $CHROME
// overrides it.

import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {parseArgs} from 'node:util';

import * as esbuild from 'esbuild';

import {chrome, puppeteer} from './chrome.mjs';
import {screenshot} from './shot.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
// Room around a case in its screenshot, for shadows and focus rings.
const MARGIN = 12;
// Device pixels per CSS pixel in screenshots, as GPUI's headless renderer.
const SCALE = 2;
// The viewport; the GPUI side draws overlay cases in one this size
// (`VIEWPORT` in crates/parity/src/format.rs).
const VIEWPORT = {width: 1000, height: 800};
// The tallest stretch of the page one screenshot holds, in CSS pixels: a
// screenshot holds 4 bytes for each device pixel, on both sides.
const MAX_SHOT_HEIGHT = 2000;
// What shows an overlay case's overlay: an open popover or modal dialog.
const OPEN_LAYER = ':popover-open, dialog[open]';
// About how many cases, over its themes and modes, one page load captures: a
// load costs about a second, and a component with more spreads over browsers.
const CASES_PER_PAGE = 200;

// An overlay case's screenshot, from the case's top-left corner: the case
// and every box and ink it paints, out to whole pixels, grown by MARGIN,
// within the viewport.
// `overlay_shot` in crates/parity/src/format.rs is the same function.
function captureRect(paint, origin) {
  let [left, top, right, bottom] = [0, 0, paint.size[0], paint.size[1]];
  for (const {rect: [x, y, w, h]} of [...paint.boxes, ...paint.ink]) {
    if (!(w > 0 && h > 0)) continue;
    left = Math.min(left, x);
    top = Math.min(top, y);
    right = Math.max(right, x + w);
    bottom = Math.max(bottom, y + h);
  }
  [left, top] = [
    Math.max(Math.floor(left) - MARGIN, -Math.floor(origin.x)),
    Math.max(Math.floor(top) - MARGIN, -Math.floor(origin.y)),
  ];
  [right, bottom] = [
    Math.min(Math.ceil(right) + MARGIN, VIEWPORT.width - Math.ceil(origin.x)),
    Math.min(Math.ceil(bottom) + MARGIN, VIEWPORT.height - Math.ceil(origin.y)),
  ];
  return {x: left, y: top, width: right - left, height: bottom - top};
}

// `parity:themes` for the harness: every theme package in package.json, so
// the workspace catalog stays the one list of themes.
const THEME_PREFIX = '@astryxdesign/theme-';
const themesModule = {
  name: 'parity-themes',
  setup(build) {
    const packages = Object.keys(
      JSON.parse(fs.readFileSync(path.join(HERE, 'package.json'), 'utf8')).dependencies,
    )
      .filter(name => name.startsWith(THEME_PREFIX))
      .sort();
    build.onResolve({filter: /^parity:/}, args => ({path: args.path, namespace: 'parity-themes'}));
    build.onLoad({filter: /^parity:themes$/, namespace: 'parity-themes'}, () => {
      const imports = packages.map((pkg, i) => `import * as theme${i} from '${pkg}';\nimport '${pkg}/fonts.css';`);
      const entries = packages.map((pkg, i) => `'${pkg.slice(THEME_PREFIX.length)}': theme${i}`);
      return {
        contents: `import 'parity:fonts';\n${imports.join('\n')}\nexport default {${entries.join(', ')}};\n`,
        resolveDir: HERE,
        loader: 'js',
      };
    });
    build.onLoad({filter: /^parity:fonts$/, namespace: 'parity-themes'}, () => {
      const css = packages.map(pkg => fs.readFileSync(path.join(HERE, 'node_modules', pkg, 'fonts.css'), 'utf8'));
      return {contents: wholeFonts(css.join('\n')), resolveDir: FONTS, loader: 'css'};
    });
  },
};

// The fonts gpui-asterism bundles, under each face Astryx's `css` declares.
// Astryx's files leave out characters their fonts have (arrows, `∙`), which a
// browser then draws with whatever the machine has installed. Rules that come
// later win, so these draw only what Astryx's do not. Fraunces has no file of
// its own to give: GPUI's are cuts by size.
const FONTS = path.resolve(HERE, '../../crates/asterism-fonts/fonts');
const STYLES = {Regular: '400', Medium: '500', SemiBold: '600', Bold: '700'};
function wholeFonts(css) {
  const declared = new Set();
  for (const [rule] of css.matchAll(/@font-face\s*{[^}]*}/g)) {
    const [, family] = /font-family:\s*['"]?([^;'"]+)/.exec(rule);
    const [, weight] = /font-weight:\s*([^;}]+)/.exec(rule);
    declared.add(`${family.trim()}/${weight.trim()}`);
  }
  return [...declared]
    .map(face => {
      const [family, weight] = face.split('/');
      const style = Object.keys(STYLES).find(style => STYLES[style] === weight);
      const file = `${family.toLowerCase().replaceAll(' ', '-')}/${family.replaceAll(' ', '')}-${style}.ttf`;
      if (!style || !fs.existsSync(path.join(FONTS, file))) return '';
      return `@font-face {font-family: '${family}'; font-weight: ${weight}; src: url('./${file}') format('truetype')}\n`;
    })
    .join('');
}

async function bundle(dir) {
  fs.mkdirSync(dir, {recursive: true});
  await esbuild.build({
    entryPoints: [path.join(HERE, 'harness.jsx')],
    bundle: true,
    outfile: path.join(dir, 'bundle.js'),
    format: 'iife',
    jsx: 'automatic',
    loader: {'.woff2': 'dataurl', '.ttf': 'dataurl'},
    define: {'process.env.NODE_ENV': '"production"'},
    logLevel: 'error',
    absWorkingDir: HERE,
    plugins: [themesModule],
  });
  // Headless Chrome reports no hover and no pointer, so hover styles never
  // match and no menu opens on hover. GPUI targets desktops: a mouse that
  // hovers, a fine pointer, for the styles and the scripts alike.
  const cssPath = path.join(dir, 'bundle.css');
  const onDesktop = text => {
    const ALWAYS = '(min-width: 0px)';
    const NEVER = '(min-width: 99999px)';
    return text
      .replaceAll(/\((any-)?hover:\s*hover\)/g, ALWAYS)
      .replaceAll(/\((any-)?hover:\s*none\)/g, NEVER)
      .replaceAll(/\((any-)?pointer:\s*fine\)/g, ALWAYS)
      .replaceAll(/\((any-)?pointer:\s*(coarse|none)\)/g, NEVER);
  };
  fs.writeFileSync(cssPath, onDesktop(fs.readFileSync(cssPath, 'utf8')));
  // A caret blinks, so a screenshot catches it or not; neither side draws one.
  const html = `<!doctype html>
<html spellcheck="false"><head><meta charset="utf-8">
<link rel="stylesheet" href="bundle.css">
<style>*,*::before,*::after,*::backdrop{transition:none!important;animation:none!important;caret-color:transparent!important}html,body{margin:0}</style>
<script>{const match = matchMedia.bind(window), onDesktop = ${onDesktop}; window.matchMedia = query => match(onDesktop(query))}</script>
</head><body><div id="root"></div><script src="bundle.js"></script></body></html>`;
  fs.writeFileSync(path.join(dir, 'index.html'), html);
  return pathToFileURL(path.join(dir, 'index.html')).href;
}

const fileOf = font => `${font.familyName}/${font.postScriptName}`;

// The name of each web font's file ("Outfit Thin SemiBold"), which Chrome
// reports, to that of its face: its CSS family and, as an installed font's
// static files have it, its weight unless regular or bold ("Outfit
// SemiBold").
async function faceNames(client, page) {
  const WEIGHTS = {500: 'Medium', 600: 'SemiBold'};
  const {names, latin} = await page.evaluate(weights => {
    const probe = document.createElement('div');
    probe.id = 'parity-faces';
    document.body.append(probe);
    const names = [...document.fonts].map(({family, weight, unicodeRange}) => {
      const name = family.replaceAll(/["']/g, '');
      const span = probe.appendChild(document.createElement('span'));
      // A character of the face's range; Latin starts with a control's.
      const [, first] = /^U\+([0-9A-F]+)/i.exec(unicodeRange);
      const code = parseInt(first, 16);
      span.textContent = code < 0x21 ? 'a' : String.fromCodePoint(code);
      Object.assign(span.style, {fontFamily: `"${name}"`, fontWeight: weight.includes(' ') ? 400 : weight});
      return weights[weight] ? `${name} ${weights[weight]}` : name;
    });
    return {names, latin: [...probe.children].map(span => span.textContent === 'a')};
  }, WEIGHTS);
  const root = (await client.send('DOM.getDocument', {depth: 0})).root.nodeId;
  const {nodeIds} = await client.send('DOM.querySelectorAll', {nodeId: root, selector: '#parity-faces > span'});
  const faces = new Map();
  // On a busy machine Chrome can draw a face it has loaded with another font
  // for some frames more, so a Latin one is asked until it answers, before
  // the others: a file may lack the first character of its range.
  const webFonts = async n => {
    for (let frame = 0; frame < 300; frame++) {
      const {fonts} = await client.send('CSS.getPlatformFontsForNode', {nodeId: nodeIds[n]});
      const custom = fonts.filter(font => font.isCustomFont);
      if (custom.length || !latin[n]) return custom;
      await page.evaluate(() => new Promise(r => requestAnimationFrame(r)));
    }
    throw new Error(`Chrome never drew with the face ${names[n]}`);
  };
  for (const n of [...names.keys()].sort((a, b) => latin[b] - latin[a])) {
    for (const font of await webFonts(n)) {
      const known = faces.get(fileOf(font));
      if (known && known !== names[n]) throw new Error(`${fileOf(font)} is both ${known} and ${names[n]}`);
      faces.set(fileOf(font), names[n]);
    }
  }
  await page.evaluate(() => document.getElementById('parity-faces').remove());
  return faces;
}

// What Chrome drew case `i`'s text with: `fonts`, the glyphs of each family
// in the elements whose text shows (has some of `ink`); `laidOut`, those in
// all of them, as GPUI also shapes text it does not show; and `runFonts`, the
// family of each text run (extract.js tags each run's element) whose
// element's text took one. The tags go after, and so do the elements that
// stand for a text field's text.
// `root`: the document's node id. `faces`: `faceNames`.
async function caseFonts(client, root, page, i, faces, ink) {
  const all = async selector => (await client.send('DOM.querySelectorAll', {nodeId: root, selector})).nodeIds;
  const [nodeIds, tagged] = await Promise.all([all(`[data-parity-case="${i}"] *`), all('[data-parity-runs]')]);
  const named = font => {
    if (!font.isCustomFont) return font;
    // A whole font's file (`wholeFonts`) has its face's name.
    const whole = [...faces.values()].includes(font.familyName) ? font.familyName : null;
    const familyName = faces.get(fileOf(font)) ?? whole;
    if (!familyName) throw new Error(`no face has the file ${fileOf(font)}`);
    return {...font, familyName};
  };
  // Nodes without their own text have no fonts.
  const fontsOf = async nodeId => {
    const {fonts} = await client.send('CSS.getPlatformFontsForNode', {nodeId}).catch(() => ({fonts: []}));
    return fonts.map(named);
  };
  const ids = [...new Set([...nodeIds, ...tagged])];
  const [drawn, attributes] = await Promise.all([
    Promise.all(ids.map(fontsOf)),
    Promise.all(tagged.map(nodeId => client.send('DOM.getAttributes', {nodeId}))),
  ]);
  const byNode = new Map(ids.map((id, n) => [id, drawn[n]]));
  const count = ids => {
    const fonts = {};
    for (const id of ids) {
      for (const f of byNode.get(id)) fonts[f.familyName] = (fonts[f.familyName] ?? 0) + f.glyphCount;
    }
    return fonts;
  };
  const shown = new Set(ink.flatMap(({text}) => (text ? [String(text.run)] : [])));
  const painted = [];
  const runFonts = {};
  for (const [n, id] of tagged.entries()) {
    const list = attributes[n].attributes;
    const runs = list[list.indexOf('data-parity-runs') + 1].split(' ');
    if (runs.some(run => shown.has(run))) painted.push(id);
    const families = new Set(byNode.get(id).map(f => f.familyName));
    if (families.size !== 1) continue;
    for (const run of runs) [runFonts[run]] = families;
  }
  await page.evaluate(() => {
    for (const el of document.querySelectorAll('[data-parity-mirror]')) el.remove();
    for (const el of document.querySelectorAll('[data-parity-runs]')) delete el.dataset.parityRuns;
  });
  return {fonts: count(painted), laidOut: count(ids), runFonts};
}

// Sends `type`, a drag event with a file, to what lies at `pointer` in the
// case, or at its center.
async function dragFile(page, i, pointer, type) {
  await page.evaluate((idx, pt, name) => {
    const el = document.querySelector(`[data-parity-case="${idx}"]`);
    el.scrollIntoView({block: 'center', inline: 'nearest'});
    const r = el.getBoundingClientRect();
    const [x, y] = pt ?? [r.width / 2, r.height / 2];
    const at = {clientX: el.dir === 'rtl' ? r.right - x : r.left + x, clientY: r.top + y};
    const dataTransfer = new DataTransfer();
    dataTransfer.items.add(new File([], 'dragged.txt'));
    document
      .elementFromPoint(at.clientX, at.clientY)
      .dispatchEvent(new DragEvent(name, {bubbles: true, cancelable: true, dataTransfer, ...at}));
  }, i, pointer, type);
}

async function applyState(page, i, state, keys = [], pointer = null, clicks = []) {
  const target = `[data-parity-case="${i}"] > *`;
  if (!state && keys.length === 0) return;
  // From the corner the case starts at: the right one, right to left.
  const inCase = point =>
    page.evaluate((idx, pt) => {
      const el = document.querySelector(`[data-parity-case="${idx}"]`);
      el.scrollIntoView({block: 'center', inline: 'nearest'});
      const r = el.getBoundingClientRect();
      return {x: el.dir === 'rtl' ? r.right - pt[0] : r.left + pt[0], y: r.top + pt[1]};
    }, i, point);
  const moveToPointer = async () => {
    const pos = await inCase(pointer);
    // An anchored layer (a Carousel's buttons) follows a scroll in the next
    // frame; the pointer would pass where it is not yet.
    await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
    await page.mouse.move(pos.x, pos.y);
  };
  for (const click of clicks) {
    const pos = await inCase(click);
    await page.mouse.click(pos.x, pos.y);
  }
  if (state === 'hover') {
    if (pointer) await moveToPointer();
    else await page.hover(target);
  } else if (state === 'pressed') {
    if (pointer) await moveToPointer();
    else await page.hover(target);
    await page.mouse.down();
  } else if (state === 'contextmenu') {
    if (pointer) await moveToPointer();
    else await page.hover(target);
    await page.mouse.down({button: 'right'});
    await page.mouse.up({button: 'right'});
  } else if (state === 'drag') {
    // Chrome moves no mouse while a file is dragged, so nothing is hovered.
    await dragFile(page, i, pointer, 'dragenter');
  } else if (state === 'focus') {
    await page.keyboard.press('Shift');
    await page.evaluate(sel => {
      const el = document.querySelector(sel);
      const selector = 'button,input,textarea,a,[tabindex]';
      // Tab's first stop, as GPUI focuses, before what only a press focuses.
      // One that is hidden takes no focus, as the copies an OverflowList
      // measures: Tab goes past it.
      const stop = `:is(${selector}):not([tabindex="-1"])`;
      const stops = el.matches(selector)
        ? [el]
        : [...el.querySelectorAll(stop), ...el.querySelectorAll(selector), el];
      const before = document.activeElement;
      for (const stop of stops) {
        stop.focus();
        if (document.activeElement !== before || stop === before) break;
      }
    }, target);
  } else if (state) {
    throw new Error(`unknown state ${state}`);
  }
  // Each key in a frame of its own, as typed: a key that opens a layer
  // moves focus into it once the layer has rendered.
  for (const chord of keys) {
    const held = chord.split('+');
    const key = held.pop();
    for (const modifier of held) await page.keyboard.down(modifier);
    await page.keyboard.press(key);
    for (const modifier of held) await page.keyboard.up(modifier);
    await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
  }
  await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
}

async function resetState(page, i, state, pointer = null) {
  if (!state) return;
  if (state === 'drag') await dragFile(page, i, pointer, 'dragleave');
  // Released away from the case, as the GPUI side does, so no click fires.
  // Moving with the button down selects text, which a later case would show.
  await page.mouse.move(0, 0);
  if (state === 'pressed') await page.mouse.up();
  await page.evaluate(() => {
    document.activeElement?.blur();
    getSelection()?.removeAllRanges();
  });
}

// The case's box in page coordinates; hovering a case can scroll it.
const pageBox = i => {
  const r = document.querySelector(`[data-parity-case="${i}"]`).getBoundingClientRect();
  const {x, y} = window.__parityOrigin(i);
  return {x: x + scrollX, y: y + scrollY, width: r.width, height: r.height};
};

// The screenshot of a case that is no overlay, from its top-left corner: its
// size on the device pixel grid, as GPUI lays it out, then rounded up to a
// whole pixel as in crates/parity/src/render.rs, grown by MARGIN.
function flatRect(box) {
  const snapped = v => Math.ceil(Math.round(v * SCALE) / SCALE);
  return {x: -MARGIN, y: -MARGIN, width: snapped(box.width) + 2 * MARGIN, height: snapped(box.height) + 2 * MARGIN};
}

const atRest = c => !c.overlay && !c.state && !c.keys?.length && !c.reducedMotion;

// Screenshots of the page that hold every case at rest: a case's own costs
// Chrome about as much as a whole page's. Returns, by case index, the
// screenshot's file and the case's `[x, y, width, height]` in it, in device
// pixels.
async function pageShots(page, cases, dir) {
  const groups = [];
  for (const [i, c] of cases.entries()) {
    if (!atRest(c)) continue;
    const box = await page.evaluate(pageBox, i);
    const rect = flatRect(box);
    const clip = {i, x: Math.round(box.x + rect.x), y: Math.round(box.y + rect.y), width: rect.width, height: rect.height};
    const group = groups.at(-1);
    if (group && clip.y + clip.height - group[0].y <= MAX_SHOT_HEIGHT) group.push(clip);
    else groups.push([clip]);
  }
  const shots = new Map();
  for (const [n, group] of groups.entries()) {
    const shot = `web-page-${n}.png`;
    const [x, y] = [Math.min(...group.map(c => c.x)), group[0].y];
    const clip = {
      x,
      y,
      width: Math.max(...group.map(c => c.x + c.width)) - x,
      height: Math.max(...group.map(c => c.y + c.height)) - y,
    };
    await screenshot(page, path.join(dir, shot), clip);
    for (const c of group) {
      shots.set(c.i, {shot, shotRect: [c.x - x, c.y - y, c.width, c.height].map(v => v * SCALE)});
    }
  }
  return shots;
}

// The environment that has Chrome draw letters as their font outlines them.
// On Linux it otherwise bends them to the pixel grid as the machine's
// fontconfig asks: up to two device pixels taller, or whole pixels wide.
function unhinted(dir) {
  if (process.platform !== 'linux') return {};
  const file = path.join(dir, 'fonts.conf');
  const edits = `
    <edit name="hinting" mode="assign"><bool>false</bool></edit>
    <edit name="hintstyle" mode="assign"><const>hintnone</const></edit>`;
  fs.writeFileSync(
    file,
    `<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <include>${process.env.FONTCONFIG_FILE ?? '/etc/fonts/fonts.conf'}</include>
  <match target="pattern">${edits}
  </match>
  <match target="font">${edits}
  </match>
</fontconfig>
`,
  );
  return {FONTCONFIG_FILE: file};
}

async function capture(page, url, spec, out, combos) {
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  // 0: the browser's own scale (`--force-device-scale-factor`).
  await page.setViewport({...VIEWPORT, deviceScaleFactor: 0});
  await page.goto(url, {waitUntil: 'load'});
  if (errors.length) throw new Error(errors.join('\n'));
  const scale = await page.evaluate(() => devicePixelRatio);
  if (scale !== SCALE) throw new Error(`Chrome draws at ${scale}x, not ${SCALE}x`);
  // Every face now: Chrome would load one when text first needs it, such as
  // an overlay's, and draw that text with another font until then.
  await page.evaluate(() => Promise.all([...document.fonts].map(face => face.load())).then(() => {}));
  const client = await page.createCDPSession();
  await client.send('DOM.enable');
  await client.send('CSS.enable');
  const faces = await faceNames(client, page);
  // One page load, so one document for every theme and case.
  const root = (await client.send('DOM.getDocument', {depth: 0})).root.nodeId;

  for (const [theme, mode] of combos) {
    // `only`: an overlay case's index, to draw it alone.
    const render = async only => {
      await page.evaluate(
        config => window.__parityRender(config),
        {component: spec.component, cases: spec.cases, theme, mode, only},
      );
      if (errors.length) throw new Error(errors.join('\n'));
    };
    await render(undefined);
    const dir = path.join(out, `${theme}-${mode}`);
    fs.mkdirSync(dir, {recursive: true});
    const shots = await pageShots(page, spec.cases, dir);
    const cases = [];
    // Cases at rest first, while the page is as their shared screenshots show
    // it: a state's reset blurs the page, a `hasAutoFocus` field included.
    // Overlay cases last: each is drawn alone, in place of the page.
    const turn = c => (atRest(c) ? 0 : c.overlay ? 2 : 1);
    const order = [...spec.cases.entries()].sort(([, a], [, b]) => turn(a) - turn(b));
    for (const [i, c] of order) {
      if (c.at && !c.overlay) throw new Error(`case ${c.name}: only an overlay case is drawn \`at\` a place`);
      if (c.reducedMotion) await page.emulateMediaFeatures([{name: 'prefers-reduced-motion', value: 'reduce'}]);
      if (c.overlay) {
        if (!c.state) {
          // Focus moved by a pointer first, as when a click opens a popover:
          // Chrome rings the focus a popover takes as it opens unless the
          // focus before it came from a pointer, and GPUI only after keyboard
          // input.
          await page.evaluate(() => {
            const target = document.createElement('button');
            target.id = 'parity-pointer';
            Object.assign(target.style, {position: 'fixed', left: '0', top: '0', width: '4px', height: '4px'});
            document.body.append(target);
          });
          await page.mouse.click(2, 2);
          await page.evaluate(() => document.getElementById('parity-pointer').remove());
        }
        await render(i);
        // A case with a state opens its overlay through it (a key on a
        // focused trigger).
        if (c.state) await applyState(page, i, c.state, c.keys, c.pointer, c.clicks);
        const open = OPEN_LAYER.split(',').map(s => `[data-parity-case="${i}"] ${s.trim()}`).join(', ');
        await page.waitForSelector(open, {timeout: 5000}).catch(() => {
          throw new Error(`overlay case ${c.name} opened no popover or dialog`);
        });
        await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
      }
      if (c.clicks && !c.state) throw new Error(`case ${c.name}: \`clicks\` come before a \`state\``);
      // An overlay may open on a timer, so only the other cases hold theirs.
      const held = !c.overlay && !atRest(c);
      if (held) await page.evaluate(() => window.__parityHoldTimers());
      if (!(c.overlay && c.state)) await applyState(page, i, c.state, c.keys, c.pointer, c.clicks);
      // Typing can grow a case past its fixed slot (a rejection's message),
      // as can focus (a Tokenizer's hidden tokens), over the case after it;
      // GPUI draws the case alone.
      const alone =
        (c.keys?.length || c.state === 'focus') && !c.overlay
          ? await page.addStyleTag({content: `[data-parity-slot]:not([data-parity-slot="${i}"]) {visibility: hidden}`})
          : null;
      const box = await page.evaluate(pageBox, i);
      const shared = shots.get(i);
      const shot = shared?.shot ?? `web-${i}.png`;
      const shoot = rect =>
        screenshot(page, path.join(dir, shot), {x: box.x + rect.x, y: box.y + rect.y, width: rect.width, height: rect.height});
      // Before the extraction, whose probe elements can make Chrome drop a
      // case's `:active`; an overlay's screenshot is of what that finds.
      if (!c.overlay && !shared) await shoot(flatRect(box));
      const paint = await page.evaluate(i => {
        const paint = window.__parityExtract(i);
        // Lays out the pseudo-elements the extraction put back: Chrome names
        // no font for text that is not laid out.
        document.body.getBoundingClientRect();
        return paint;
      }, i);
      const rect = c.overlay ? captureRect(paint, box) : flatRect(box);
      if (c.overlay) await shoot(rect);
      // The GPUI capture keeps the glyphs its screenshot holds whole
      // (`within` in crates/parity/src/render.rs); text spilling out of a
      // case is left out of both.
      if (!c.overlay) {
        const [right, bottom] = [rect.x + rect.width, rect.y + rect.height];
        paint.ink = paint.ink.filter(({rect: [x, y, w, h]}) =>
          x >= rect.x - 0.01 && y >= rect.y - 0.01 && x + w <= right + 0.01 && y + h <= bottom + 0.01);
      }
      const fonts = await caseFonts(client, root, page, i, faces, paint.ink);
      await alone?.evaluate(style => style.remove());
      await resetState(page, i, c.state, c.pointer);
      // Once the pointer has left, which cancels a tooltip about to open.
      if (held) await page.evaluate(() => window.__parityReleaseTimers());
      if (c.reducedMotion) await page.emulateMediaFeatures([]);
      cases[i] = {name: c.name, ...paint, ...fonts, shot, ...(shared && {shotRect: shared.shotRect}), ...(c.overlay ? {shotOrigin: [rect.x, rect.y]} : {})};
    }
    fs.writeFileSync(
      path.join(dir, 'web.json'),
      `${JSON.stringify({component: spec.component, theme, mode, margin: MARGIN, scale: SCALE, cases}, null, 1)}\n`,
    );
  }
}

async function main(argv) {
  const {values, positionals} = parseArgs({
    args: argv,
    options: {out: {type: 'string'}, browsers: {type: 'string', default: '1'}},
    allowPositionals: true,
  });
  if (!values.out || positionals.length === 0) throw new Error('usage: run.mjs --out <dir> <component>=<theme:mode,...> ...');
  const out = path.resolve(values.out);
  const tasks = positionals.flatMap(component => {
    const [name, list] = component.split('=');
    const dir = path.join(out, name);
    const spec = JSON.parse(fs.readFileSync(path.join(dir, 'cases.json'), 'utf8'));
    const combos = list.split(',').map(c => c.split(':'));
    const perPage = Math.ceil(CASES_PER_PAGE / spec.cases.length);
    return Array.from({length: Math.ceil(combos.length / perPage)}, (_, n) => {
      const mine = combos.slice(n * perPage, (n + 1) * perPage);
      return {name, dir, spec, combos: mine, size: spec.cases.length * mine.length};
    });
  });
  // The most cases first, so that no long capture is left to run alone.
  tasks.sort((a, b) => b.size - a.size);

  const web = path.join(out, '.web');
  const url = await bundle(web);
  const options = {
    ...(await chrome()),
    // As on a screen of that scale. DevTools' emulation of one keeps some of
    // a 1x screen's layout: borders in whole CSS pixels (1.5px is 1px), and
    // web fonts' baselines without the adjustment for subpixel text.
    args: [
      '--force-color-profile=srgb',
      '--hide-scrollbars',
      `--force-device-scale-factor=${SCALE}`,
      // `TextMetrics.getActualBoundingBox`, which extract.js measures with.
      '--enable-blink-features=ExtendedTextMetrics',
    ],
    defaultViewport: null,
    env: {...process.env, ...unhinted(web)},
  };
  // One browser per worker, not one page each in a shared browser: only a
  // browser's front page has focus, and focus rings need it.
  await Promise.all(
    Array.from({length: Math.min(Number(values.browsers), tasks.length)}, async () => {
      let browser;
      for (let task = tasks.shift(); task; task = tasks.shift()) {
        try {
          if (!browser?.connected) browser = await puppeteer.launch(options);
          const page = await browser.newPage();
          await capture(page, url, task.spec, task.dir, task.combos);
          await page.close();
        } catch (error) {
          console.error(`parity-web: ${task.name}: ${error.stack ?? error.message}`);
          process.exitCode = 1;
          await browser?.close().catch(() => {});
          browser = undefined;
        }
      }
      await browser?.close();
    }),
  );
  fs.rmSync(web, {recursive: true});
}
try {
  await main(process.argv.slice(2));
} catch (error) {
  console.error(`parity-web: ${error.stack ?? error.message}`);
  process.exitCode = 1;
}
