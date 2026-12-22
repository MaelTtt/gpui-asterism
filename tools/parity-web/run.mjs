// Renders one component's parity cases with the real Astryx web package in
// headless Chrome and writes, per theme and mode, what each case paints
// (web.json) and a screenshot of it: web-<case>.png, or for the cases at
// rest, part of one of their page (web-page-<n>.png).
//
// Usage: node run.mjs --cases <cases.json> --out <dir> --combos <theme:mode,...>
//        [--jobs <browsers>]
// Chrome is the pinned build in chrome.mjs, downloaded on first use; $CHROME
// overrides it.

import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';

import * as esbuild from 'esbuild';

import {chrome, puppeteer} from './chrome.mjs';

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

function arg(argv, name) {
  const at = argv.indexOf(name);
  if (at === -1 || at + 1 >= argv.length) throw new Error(`missing ${name}`);
  return argv[at + 1];
}

// `parity:themes` for the harness: every theme package in package.json, so
// the workspace catalog stays the one list of themes.
const THEME_PREFIX = '@astryxdesign/theme-';
const themesModule = {
  name: 'parity-themes',
  setup(build) {
    build.onResolve({filter: /^parity:themes$/}, args => ({path: args.path, namespace: 'parity-themes'}));
    build.onLoad({filter: /.*/, namespace: 'parity-themes'}, () => {
      const packages = Object.keys(
        JSON.parse(fs.readFileSync(path.join(HERE, 'package.json'), 'utf8')).dependencies,
      )
        .filter(name => name.startsWith(THEME_PREFIX))
        .sort();
      const imports = packages.map((pkg, i) => `import * as theme${i} from '${pkg}';`);
      const entries = packages.map((pkg, i) => `'${pkg.slice(THEME_PREFIX.length)}': theme${i}`);
      return {
        contents: `${imports.join('\n')}\nexport default {${entries.join(', ')}};\n`,
        resolveDir: HERE,
        loader: 'js',
      };
    });
  },
};

async function bundle(dir) {
  fs.mkdirSync(dir, {recursive: true});
  await esbuild.build({
    entryPoints: [path.join(HERE, 'harness.jsx')],
    bundle: true,
    outfile: path.join(dir, 'bundle.js'),
    format: 'iife',
    jsx: 'automatic',
    define: {'process.env.NODE_ENV': '"production"'},
    logLevel: 'error',
    absWorkingDir: HERE,
    plugins: [themesModule],
  });
  // Headless Chrome reports no hover and no pointer, so hover styles never
  // match. GPUI targets desktops: a mouse that hovers, a fine pointer.
  const cssPath = path.join(dir, 'bundle.css');
  const ALWAYS = '(min-width: 0px)';
  const NEVER = '(min-width: 99999px)';
  const css = fs
    .readFileSync(cssPath, 'utf8')
    .replaceAll(/\((any-)?hover:\s*hover\)/g, ALWAYS)
    .replaceAll(/\((any-)?hover:\s*none\)/g, NEVER)
    .replaceAll(/\((any-)?pointer:\s*fine\)/g, ALWAYS)
    .replaceAll(/\((any-)?pointer:\s*(coarse|none)\)/g, NEVER);
  fs.writeFileSync(cssPath, css);
  // A caret blinks, so a screenshot catches it or not; neither side draws one.
  const html = `<!doctype html>
<html><head><meta charset="utf-8">
<link rel="stylesheet" href="bundle.css">
<style>*,*::before,*::after,*::backdrop{transition:none!important;animation:none!important;caret-color:transparent!important}html,body{margin:0}</style>
</head><body><div id="root"></div><script src="bundle.js"></script></body></html>`;
  fs.writeFileSync(path.join(dir, 'index.html'), html);
  return pathToFileURL(path.join(dir, 'index.html')).href;
}

// `root`: the document's node id.
async function platformFonts(client, root, i) {
  const {nodeIds} = await client.send('DOM.querySelectorAll', {
    nodeId: root,
    selector: `[data-parity-case="${i}"] *`,
  });
  const families = new Map();
  for (const nodeId of nodeIds) {
    try {
      const {fonts} = await client.send('CSS.getPlatformFontsForNode', {nodeId});
      for (const f of fonts) families.set(f.familyName, (families.get(f.familyName) ?? 0) + f.glyphCount);
    } catch {
      // Nodes without their own text have no fonts.
    }
  }
  return Object.fromEntries(families);
}

// The family Chrome drew each text run with (extract.js tags each run's
// element), where it drew the element's text with one; the tags go after.
async function runFonts(client, root, page) {
  const {nodeIds} = await client.send('DOM.querySelectorAll', {nodeId: root, selector: '[data-parity-runs]'});
  const out = {};
  for (const nodeId of nodeIds) {
    const {attributes} = await client.send('DOM.getAttributes', {nodeId});
    const runs = attributes[attributes.indexOf('data-parity-runs') + 1].split(' ');
    const {fonts} = await client.send('CSS.getPlatformFontsForNode', {nodeId}).catch(() => ({fonts: []}));
    const families = [...new Set(fonts.map(f => f.familyName))];
    if (families.length === 1) for (const run of runs) out[run] = families[0];
  }
  await page.evaluate(() => {
    for (const el of document.querySelectorAll('[data-parity-runs]')) delete el.dataset.parityRuns;
  });
  return out;
}

async function applyState(page, i, state, keys = [], pointer = null) {
  const target = `[data-parity-case="${i}"] > *`;
  if (!state && keys.length === 0) return;
  const moveToPointer = async () => {
    const pos = await page.evaluate((idx, pt) => {
      const el = document.querySelector(`[data-parity-case="${idx}"]`);
      el.scrollIntoView({block: 'center', inline: 'nearest'});
      const r = el.getBoundingClientRect();
      return {x: r.left + pt[0], y: r.top + pt[1]};
    }, i, pointer);
    await page.mouse.move(pos.x, pos.y);
  };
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
  } else if (state === 'focus') {
    await page.keyboard.press('Shift');
    await page.evaluate(sel => {
      const el = document.querySelector(sel);
      const selector = 'button,input,textarea,a,[tabindex]';
      const focusable = el.matches(selector) ? el : el.querySelector(selector);
      (focusable ?? el).focus();
    }, target);
  } else if (state) {
    throw new Error(`unknown state ${state}`);
  }
  // Each key in a frame of its own, as typed: a key that opens a layer
  // moves focus into it once the layer has rendered.
  for (const key of keys) {
    await page.keyboard.press(key);
    await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
  }
  await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
}

async function resetState(page, state) {
  if (!state) return;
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
  return {x: r.left + scrollX, y: r.top + scrollY, width: r.width, height: r.height};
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
    await page.screenshot({path: path.join(dir, shot), clip, captureBeyondViewport: true}).catch(e => {
      throw new Error(`cases at rest: screenshot of ${JSON.stringify(clip)} failed: ${e.message}`);
    });
    for (const c of group) {
      shots.set(c.i, {shot, shotRect: [c.x - x, c.y - y, c.width, c.height].map(v => v * SCALE)});
    }
  }
  return shots;
}

async function capture(browser, url, spec, out, combos) {
  const page = await browser.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  await page.setViewport({...VIEWPORT, deviceScaleFactor: SCALE});
  await page.goto(url, {waitUntil: 'load'});
  if (errors.length) throw new Error(errors.join('\n'));
  const client = await page.createCDPSession();
  await client.send('DOM.enable');
  await client.send('CSS.enable');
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
    let alone = false;
    const dir = path.join(out, `${theme}-${mode}`);
    fs.mkdirSync(dir, {recursive: true});
    const shots = await pageShots(page, spec.cases, dir);
    const cases = [];
    for (const [i, c] of spec.cases.entries()) {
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
        alone = true;
        // A case with a state opens its overlay through it (a key on a
        // focused trigger).
        if (c.state) await applyState(page, i, c.state, c.keys, c.pointer);
        const open = OPEN_LAYER.split(',').map(s => `[data-parity-case="${i}"] ${s.trim()}`).join(', ');
        await page.waitForSelector(open, {timeout: 5000}).catch(() => {
          throw new Error(`overlay case ${c.name} opened no popover or dialog`);
        });
        await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
      } else if (alone) {
        await render(undefined);
        alone = false;
      }
      if (!(c.overlay && c.state)) await applyState(page, i, c.state, c.keys, c.pointer);
      const paint = await page.evaluate(i => window.__parityExtract(i), i);
      const box = await page.evaluate(pageBox, i);
      const rect = c.overlay ? captureRect(paint, box) : flatRect(box);
      // The GPUI capture keeps the glyphs its screenshot holds whole
      // (`within` in crates/parity/src/render.rs); text spilling out of a
      // case is left out of both.
      if (!c.overlay) {
        const [right, bottom] = [rect.x + rect.width, rect.y + rect.height];
        paint.ink = paint.ink.filter(({rect: [x, y, w, h]}) =>
          x >= rect.x - 0.01 && y >= rect.y - 0.01 && x + w <= right + 0.01 && y + h <= bottom + 0.01);
      }
      const shared = shots.get(i);
      const shot = shared?.shot ?? `web-${i}.png`;
      if (!shared) {
        const clip = {x: box.x + rect.x, y: box.y + rect.y, width: rect.width, height: rect.height};
        await page.screenshot({path: path.join(dir, shot), clip, captureBeyondViewport: true}).catch(e => {
          throw new Error(`case ${c.name}: screenshot of ${JSON.stringify(clip)} failed: ${e.message}`);
        });
      }
      const fonts = await platformFonts(client, root, i);
      const fontsByRun = await runFonts(client, root, page);
      await resetState(page, c.state);
      if (c.reducedMotion) await page.emulateMediaFeatures([]);
      cases.push({name: c.name, ...paint, fonts, runFonts: fontsByRun, shot, ...(shared && {shotRect: shared.shotRect}), ...(c.overlay ? {shotOrigin: [rect.x, rect.y]} : {})});
    }
    fs.writeFileSync(
      path.join(dir, 'web.json'),
      `${JSON.stringify({component: spec.component, theme, mode, margin: MARGIN, scale: SCALE, cases}, null, 1)}\n`,
    );
  }
}

async function main(argv) {
  const spec = JSON.parse(fs.readFileSync(arg(argv, '--cases'), 'utf8'));
  const out = path.resolve(arg(argv, '--out'));
  const combos = arg(argv, '--combos').split(',').map(c => c.split(':'));
  const jobs = argv.includes('--jobs') ? Number(arg(argv, '--jobs')) : 1;

  const web = path.join(out, '.web');
  const url = await bundle(web);
  const options = {
    ...(await chrome()),
    args: ['--force-color-profile=srgb', '--hide-scrollbars'],
  };
  // One browser per worker, not one page each in a shared browser: only a
  // browser's front page has focus, and focus rings need it.
  const workers = Math.max(1, Math.min(jobs, combos.length));
  const share = Array.from({length: workers}, (_, w) => combos.filter((_, k) => k % workers === w));
  await Promise.all(
    share.map(async mine => {
      const browser = await puppeteer.launch(options);
      try {
        await capture(browser, url, spec, out, mine);
      } finally {
        await browser.close();
      }
    }),
  );
  // Several megabytes, the same for every component.
  fs.rmSync(web, {recursive: true});
}
try {
  await main(process.argv.slice(2));
} catch (error) {
  console.error(`parity-web: ${error.stack ?? error.message}`);
  process.exitCode = 1;
}
