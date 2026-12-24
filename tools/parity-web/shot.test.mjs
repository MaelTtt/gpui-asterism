// Which screenshots shot.mjs keeps: `pnpm test` in this directory.

import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {after, before, test} from 'node:test';

import {chrome, puppeteer} from './chrome.mjs';
import {screenshot} from './shot.mjs';

const VIEW = {width: 1000, height: 800, x: 0, y: 0};
const TALL = {x: 0, y: 0, width: 100, height: 3000};

let dir;
let file;

before(() => {
  dir = fs.mkdtempSync(path.join(os.tmpdir(), 'parity-shot-'));
  file = path.join(dir, 'shot.png');
});

after(() => fs.rmSync(dir, {recursive: true}));

// A page whose screenshots are `shots`, one after the other: the one kept, and
// the height of the viewport each was taken in.
async function shoot(shots, clip = TALL) {
  let height = VIEW.height;
  const heights = [];
  const page = {
    evaluate: async () => VIEW,
    viewport: () => ({width: VIEW.width, height: VIEW.height}),
    setViewport: async viewport => {
      ({height} = viewport);
    },
    screenshot: async () => {
      heights.push(height);
      return Buffer.from(shots[heights.length - 1]);
    },
  };
  await screenshot(page, file, clip).finally(() => assert.equal(height, VIEW.height, 'the viewport is put back'));
  return {kept: fs.readFileSync(file, 'utf8'), heights};
}

test('a screenshot the next one repeats is kept', async () => {
  assert.deepEqual(await shoot(['whole', 'whole']), {kept: 'whole', heights: [3000, 3000]});
});

test('one Chrome took before it painted the page is not', async () => {
  assert.equal((await shoot(['blank', 'whole', 'whole'])).kept, 'whole');
  assert.equal((await shoot(['whole', 'blank', 'whole', 'whole'])).kept, 'whole');
});

test('a page that never settles fails', async () => {
  await assert.rejects(shoot(['1', '2', '3', '4', '5', '6', '7']), /no two of 6 screenshots/);
});

test('a clip in the viewport takes one screenshot', async () => {
  assert.deepEqual(await shoot(['whole'], {...TALL, height: 800}), {kept: 'whole', heights: [800]});
});

test('Chrome shows a clip past the viewport where the page has it', async () => {
  // At 2x as run.mjs launches it: under emulation the page scrolls by whole
  // pixels only.
  const browser = await puppeteer.launch({
    ...(await chrome()),
    args: ['--force-color-profile=srgb', '--hide-scrollbars', '--force-device-scale-factor=2'],
    defaultViewport: null,
  });
  try {
    const page = await browser.newPage();
    await page.setViewport({width: 400, height: 300, deviceScaleFactor: 0});
    // Rows of 100px, each a color that gives its number, and a layer of its
    // own in each.
    const rows = Array.from(
      {length: 90},
      (_, i) => `<div style="height:100px;background:rgb(${i},0,0)"><i style="display:block;width:50px;height:50px;background:rgb(${i},255,0);will-change:transform"></i></div>`,
    );
    const target = '<button style="position:absolute;left:300px;top:400.5px;height:20px;box-sizing:border-box"></button>';
    await page.setContent(`<body style="margin:0">${rows.join('')}${target}</body>`);
    // Reached by a taller viewport, by scrolling down and by scrolling up.
    for (const y of [300, 6000, 0]) {
      // Hovering an element can leave the page at a half pixel.
      await page.evaluate(() => scrollTo(0, 0));
      await page.hover('button');
      const start = await page.evaluate(() => scrollY);
      assert.equal(start % 1, 0.5, `the page starts at a half pixel, not ${start}`);
      await screenshot(page, file, {x: 0, y, width: 200, height: 2000});
      const colors = await page.evaluate(async png => {
        const image = new Image();
        image.src = `data:image/png;base64,${png}`;
        await image.decode();
        const canvas = new OffscreenCanvas(image.width, image.height);
        const ctx = canvas.getContext('2d');
        ctx.drawImage(image, 0, 0);
        const at = (x, y) => [...ctx.getImageData(x * 2, y * 2, 1, 1).data.slice(0, 2)];
        return Array.from({length: 20}, (_, i) => [at(150, i * 100 + 25), at(25, i * 100 + 25)]);
      }, fs.readFileSync(file, 'base64'));
      const expected = Array.from({length: 20}, (_, i) => [[y / 100 + i, 0], [y / 100 + i, 255]]);
      assert.deepEqual(colors, expected, `from ${y}`);
      assert.deepEqual(await page.evaluate(() => [innerHeight, scrollY]), [300, start], 'the page is put back');
    }
  } finally {
    await browser.close();
  }
});
