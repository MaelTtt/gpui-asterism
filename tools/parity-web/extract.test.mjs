// What extract.js records of tables with collapsed borders, checked against
// the pixels Chrome paints: `pnpm test` in this directory.

import assert from 'node:assert/strict';
import path from 'node:path';
import {after, before, test} from 'node:test';
import {fileURLToPath} from 'node:url';

import * as esbuild from 'esbuild';

import {chrome, puppeteer} from './chrome.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const SCALE = 2;
const SIZE = {width: 170, height: 80};

let browser;
let script;

before(async () => {
  const bundle = await esbuild.build({
    stdin: {contents: "export {extractCase} from './extract.js';", resolveDir: HERE},
    bundle: true,
    write: false,
    format: 'iife',
    globalName: 'parity',
  });
  script = bundle.outputFiles[0].text;
  browser = await puppeteer.launch({
    ...(await chrome()),
    args: ['--force-color-profile=srgb', `--force-device-scale-factor=${SCALE}`, '--enable-blink-features=ExtendedTextMetrics'],
    defaultViewport: null,
  });
});

after(() => browser?.close());

// Three rows of three cells with a divider between each two, the middle row
// filled. `row` styles that row, `cells` its cells.
function table({row = 'background:#ff000080', cells}) {
  const cell = (r, c) =>
    [
      'padding:0;height:20px;box-sizing:border-box',
      r < 2 ? 'border-bottom:1px solid #0000ff80' : '',
      c < 2 ? 'border-right:1px solid #0000ff80' : '',
      r === 1 ? cells[c] : '',
    ].join(';');
  const rows = [0, 1, 2].map(r => `<tr style="${r === 1 ? row : ''}">${[0, 1, 2].map(c => `<td style="${cell(r, c)}"></td>`).join('')}</tr>`);
  return `<table style="table-layout:fixed;width:150px;border-collapse:collapse;border-spacing:0">${rows.join('')}</table>`;
}

// The device pixels where the recorded boxes and the screenshot disagree on
// whether there is a fill or a divider, and how many have each.
async function compare(html) {
  const page = await browser.newPage();
  try {
    await page.setContent(`<!doctype html><body style="margin:0;background:#fff"><div id="case">${html}</div></body>`);
    await page.addScriptTag({content: script});
    const png = await page.screenshot({encoding: 'base64', clip: {x: 0, y: 0, ...SIZE}});
    return await page.evaluate(
      async (png, scale) => {
        const {boxes, warnings} = parity.extractCase(document.getElementById('case'));
        const image = new Image();
        image.src = `data:image/png;base64,${png}`;
        await image.decode();
        const canvas = document.createElement('canvas');
        [canvas.width, canvas.height] = [image.width, image.height];
        const ctx = canvas.getContext('2d');
        ctx.drawImage(image, 0, 0);
        const {data} = ctx.getImageData(0, 0, image.width, image.height);
        const within = (x, y, [left, top, right, bottom]) => x > left && x < right && y > top && y < bottom;
        const found = {fill: 0, divider: 0, apart: [], warnings};
        for (let j = 0; j < image.height; j++) {
          for (let i = 0; i < image.width; i++) {
            const [x, y] = [(i + 0.5) / scale, (j + 0.5) / scale];
            const recorded = {fill: false, divider: false};
            for (const {rect, border, background} of boxes) {
              const outer = [rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3]];
              const inner = [outer[0] + border[3], outer[1] + border[0], outer[2] - border[1], outer[3] - border[2]];
              // A white box shows no fill, and does not take away one recorded
              // under it.
              if (within(x, y, inner)) recorded.fill ||= Boolean(background) && !/^#ffffff/i.test(background);
              else if (within(x, y, outer)) recorded.divider = true;
            }
            // Over white, the red fill takes blue away and the blue divider
            // takes red away.
            const [red, , blue] = data.slice(4 * (j * image.width + i));
            const painted = {fill: blue < 245, divider: red < 140};
            for (const what of ['fill', 'divider']) {
              if (painted[what]) found[what]++;
              if (painted[what] !== recorded[what]) found.apart.push(`${what} at ${x},${y}: painted ${painted[what]}`);
            }
          }
        }
        return found;
      },
      png,
      SCALE,
    );
  } finally {
    await page.close();
  }
}

const CLIPS = 'overflow:hidden';
const STICKY = 'position:sticky;left:0';
const OWN = 'background:#ff000080;background-clip:padding-box';

const cases = {
  'a plain row fills under half of the dividers around it': {cells: ['', '', '']},
  'cells that clip their overflow keep the fill off the dividers': {cells: [CLIPS, CLIPS, CLIPS]},
  'each cell of a row goes by its own style': {cells: ['', CLIPS, STICKY]},
  'a positioned row keeps its fill off the dividers': {row: 'background:#ff000080;position:relative', cells: ['', '', '']},
  'a translucent row keeps its fill off the dividers': {row: 'background:#ff000080;opacity:0.99', cells: ['', '', '']},
  "a cell's own background clipped to its padding box": {row: '', cells: [OWN, `${OWN};${STICKY}`, '']},
};

for (const [name, spec] of Object.entries(cases)) {
  test(name, async () => {
    const {fill, divider, apart, warnings} = await compare(table(spec));
    assert.deepEqual(warnings, []);
    assert.ok(fill > 0 && divider > 0, `the screenshot shows ${fill} filled and ${divider} divider pixels`);
    assert.deepEqual(apart.slice(0, 8), [], `${apart.length} pixels are recorded otherwise than painted`);
  });
}

test('a table with borders of its own records every line once, where it is', async () => {
  const bordered = table({row: '', cells: ['', '', '']}).replace('border-spacing:0', 'border:1px solid #0000ff80');
  const {divider, apart, warnings} = await compare(bordered);
  assert.deepEqual(warnings, []);
  assert.ok(divider > 0, 'the screenshot shows dividers');
  assert.deepEqual(apart.slice(0, 8), [], `${apart.length} pixels are recorded otherwise than painted`);
});

// The left edges of the boxes recorded for the middle row's cells.
async function lefts(cells) {
  const page = await browser.newPage();
  try {
    await page.setContent(`<!doctype html><body style="margin:0"><div id="case">${table({row: '', cells})}</div></body>`);
    await page.addScriptTag({content: script});
    return await page.evaluate(() => {
      const {boxes} = parity.extractCase(document.getElementById('case'));
      return boxes.filter(({rect}) => rect[1] > 15 && rect[1] < 25).map(({rect}) => rect[0]);
    });
  } finally {
    await page.close();
  }
}

test("a cell starts where its neighbor's line ends, or under it with its fill", async () => {
  assert.deepEqual(await lefts(['', '', 'border-bottom:1px solid #0000ff80']), [0, 50.5, 100.5]);
  const filled = 'background:#ff000080';
  assert.deepEqual(await lefts(['', filled, filled]), [0, 50, 100]);
});

// The last cell of the middle row kept at the right edge of a narrower
// scroller, where it lies over the red cell before it.
const pinned = (style, dir = 'ltr') =>
  `<div dir="${dir}" style="width:110px;overflow:hidden">${table({
    row: '',
    cells: ['', OWN, `${style};background-clip:padding-box;position:sticky;inset-inline-end:0`],
  })}</div>`;

const covers = {
  'a cell under an opaque pinned one is recorded as far as it shows': 'background:#fff;z-index:1',
  'a cell over a pinned one is recorded whole': 'background:#fff;z-index:-1',
  'a cell under a translucent pinned one is recorded whole': 'background:#ffffff40;z-index:1',
  'a cell under a faded pinned one is recorded whole': 'background:#fff;z-index:1;opacity:0.25',
};

for (const [name, style] of Object.entries(covers)) {
  for (const dir of ['ltr', 'rtl']) {
    test(`${name} (${dir})`, async () => {
      const {fill, apart, warnings} = await compare(pinned(style, dir));
      assert.deepEqual(warnings, []);
      const fills = apart.filter(pixel => pixel.startsWith('fill'));
      assert.ok(fill > 0, 'the red cell shows');
      assert.deepEqual(fills.slice(0, 8), [], `${fills.length} pixels are recorded otherwise than painted`);
    });
  }
}

test('an opaque pinned cell hides part of the cell under it', async () => {
  const [under, over] = [await compare(pinned('background:#fff;z-index:1')), await compare(pinned('background:#fff;z-index:-1'))];
  assert.ok(under.fill < over.fill, `${under.fill} red pixels under it, ${over.fill} over it`);
});

// The columns, in CSS pixels, a red line-through is painted across, and those
// recorded for it.
async function struck(style, text) {
  const page = await browser.newPage();
  try {
    await page.setContent(
      `<!doctype html><body style="margin:0;background:#fff"><div id="case"><div style="font:16px/20px sans-serif;overflow:hidden;color:#0000ff;text-decoration:line-through #ff0000;${style}">${text}</div></div></body>`,
    );
    await page.addScriptTag({content: script});
    const png = await page.screenshot({encoding: 'base64', clip: {x: 0, y: 0, ...SIZE}});
    return await page.evaluate(
      async (png, scale) => {
        const {decorations} = parity.extractCase(document.getElementById('case'));
        const image = new Image();
        image.src = `data:image/png;base64,${png}`;
        await image.decode();
        const canvas = document.createElement('canvas');
        [canvas.width, canvas.height] = [image.width, image.height];
        const ctx = canvas.getContext('2d');
        ctx.drawImage(image, 0, 0);
        const {data} = ctx.getImageData(0, 0, image.width, image.height);
        let [left, right] = [Infinity, -Infinity];
        for (let at = 0; at < data.length; at += 4) {
          if (data[at] < 200 || data[at + 1] > 60 || data[at + 2] > 60) continue;
          const x = (at / 4) % image.width;
          [left, right] = [Math.min(left, x), Math.max(right, x + 1)];
        }
        return {
          painted: [left / scale, right / scale],
          recorded: decorations.map(({rect}) => [rect[0], rect[0] + rect[2]]),
        };
      },
      png,
      SCALE,
    );
  } finally {
    await page.close();
  }
}

const CLAMP = 'display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2';
const lines = {
  'a line-through ends where an ellipsis cuts its text': ['width:120px;white-space:nowrap;text-overflow:ellipsis', 'Quarterly revenue report'],
  'a line-through of a text that fits is recorded whole': ['width:150px;white-space:nowrap;text-overflow:ellipsis', 'Quarterly'],
  'a line-through ends where a clamp cuts its last line': [`${CLAMP};width:60px`, 'ab abcdefgh abcdef'],
  'a line-through is not recorded on lines a clamp hides': [`${CLAMP};width:150px`, 'ab<br>abc<br>a longer line'],
  'a line-through ends where a clamp cuts the last line of a block in it': [`${CLAMP};width:60px`, '<span style="display:block">ab abcdefgh abcdef</span>'],
  'a clamp cuts no line of a flex container in it': [`${CLAMP};width:150px`, '<span style="display:flex;width:60px">ab abcdef abcdefgh</span>'],
  'a right-to-left line-through starts where an ellipsis cuts its text': ['direction:rtl;width:120px;white-space:nowrap;text-overflow:ellipsis', 'Quarterly revenue report'],
  'a right-to-left line-through leaves out the full stop an ellipsis hides': ['direction:rtl;width:120px;white-space:nowrap;text-overflow:ellipsis', 'Quarterly revenue report.'],
  'a right-to-left line-through of a text that fits is recorded whole': ['direction:rtl;width:150px;white-space:nowrap;text-overflow:ellipsis', 'Quarterly.'],
  'a right-to-left line-through starts where a clamp cuts its last line': [`${CLAMP};direction:rtl;width:60px`, 'ab abcdefgh abcdef'],
};

for (const [name, [style, text]] of Object.entries(lines)) {
  test(name, async () => {
    const {painted, recorded} = await struck(style, text);
    assert.ok(painted[1] > painted[0], 'the line shows');
    assert.ok(recorded.length > 0, 'the line is recorded');
    for (const span of recorded) {
      for (const side of [0, 1]) {
        assert.ok(Math.abs(span[side] - painted[side]) <= 1, `recorded ${span}, painted ${painted}`);
      }
    }
  });
}

// The columns, in CSS pixels, a field's red text is painted across, and those
// recorded for it.
async function typed(field) {
  const page = await browser.newPage();
  try {
    await page.setContent(
      `<!doctype html><style>input,textarea{font:16px/20px sans-serif;color:#f00;width:150px;box-sizing:border-box;margin:0;padding:4px 10px;border:1px solid #00f;resize:none}</style><body style="margin:0;background:#fff"><div id="case">${field}</div></body>`,
    );
    await page.addScriptTag({content: script});
    const png = await page.screenshot({encoding: 'base64', clip: {x: 0, y: 0, ...SIZE}});
    return await page.evaluate(
      async (png, scale) => {
        const {ink} = parity.extractCase(document.getElementById('case'));
        const image = new Image();
        image.src = `data:image/png;base64,${png}`;
        await image.decode();
        const canvas = document.createElement('canvas');
        [canvas.width, canvas.height] = [image.width, image.height];
        const ctx = canvas.getContext('2d');
        ctx.drawImage(image, 0, 0);
        const {data} = ctx.getImageData(0, 0, image.width, image.height);
        let [left, right] = [Infinity, -Infinity];
        for (let at = 0; at < data.length; at += 4) {
          if (data[at] < 200 || data[at + 1] > 150 || data[at + 2] > 150) continue;
          const x = (at / 4) % image.width;
          [left, right] = [Math.min(left, x), Math.max(right, x + 1)];
        }
        const glyphs = ink.filter(({what}) => what?.startsWith('glyph'));
        return {
          painted: [left / scale, right / scale],
          recorded: [
            Math.min(...glyphs.map(({rect}) => rect[0])),
            Math.max(...glyphs.map(({rect}) => rect[0] + rect[2])),
          ],
        };
      },
      png,
      SCALE,
    );
  } finally {
    await page.close();
  }
}

test('a case is measured from its left edge, and right to left from its right one', async () => {
  const page = await browser.newPage();
  try {
    await page.setContent(
      '<!doctype html><style>[id]{margin-left:.4px;width:82.6px}i{display:block;width:10px;height:10px;background:red}</style><body style="margin:0"><div id="ltr"><i></i></div><div id="rtl" dir="rtl"><i></i></div></body>',
    );
    await page.addScriptTag({content: script});
    const x = await page.evaluate(() =>
      ['ltr', 'rtl'].map(id => parity.extractCase(document.getElementById(id)).boxes[0].rect[0]),
    );
    // 82.6px take 83 whole ones, whose last 10 the box fills.
    assert.deepEqual(x, [0, 73]);
  } finally {
    await page.close();
  }
});

test('a letter is measured alike whichever way the document runs', async () => {
  const inkIn = async dir => {
    const page = await browser.newPage();
    try {
      await page.setContent(
        `<!doctype html><html dir="${dir}"><body style="margin:0"><div id="case" dir="ltr" style="width:90px"><p>Ada</p></div></body></html>`,
      );
      await page.addScriptTag({content: script});
      return await page.evaluate(() => {
        const {ink} = parity.extractCase(document.getElementById('case'));
        return ink.map(({rect: [x, , width]}) => [x, width]);
      });
    } finally {
      await page.close();
    }
  };
  const ink = await inkIn('ltr');
  assert.equal(ink.length, 3);
  assert.deepEqual(await inkIn('rtl'), ink);
});

const fields = {
  'an input': '<input value="Ada.">',
  'a right-to-left input': '<input dir="rtl" value="Ada.">',
  'an input of its own direction on a right-to-left page': '<div dir="rtl" style="width:150px"><input dir="ltr" style="text-align:-webkit-match-parent" value="Ada."></div>',
  'an input aligned to its end': '<input style="text-align:right" value="Ada.">',
  'a right-to-left text area': '<textarea dir="rtl">Ada.</textarea>',
};

for (const [name, field] of Object.entries(fields)) {
  test(`the text of ${name} is recorded where it is painted`, async () => {
    const {painted, recorded} = await typed(field);
    assert.ok(painted[1] > painted[0], 'the text shows');
    for (const side of [0, 1]) {
      assert.ok(Math.abs(recorded[side] - painted[side]) <= 1, `recorded ${recorded}, painted ${painted}`);
    }
  });
}

// The boxes recorded for an element whose `::after` has these styles, and
// whether the screenshot has red where that outlines the element's edge.
async function outlined(styles) {
  const page = await browser.newPage();
  try {
    await page.setContent(
      `<!doctype html><style>#ring{position:relative;width:100px;height:40px}#ring::after{content:"";position:absolute;inset:0;outline:2px solid #f00;outline-offset:-2px;${styles}}</style><body style="margin:0;background:#fff"><div id="case"><div id="ring"></div></div></body>`,
    );
    await page.addScriptTag({content: script});
    const png = await page.screenshot({encoding: 'base64', clip: {x: 0, y: 0, ...SIZE}});
    return await page.evaluate(async png => {
      const {boxes} = parity.extractCase(document.getElementById('case'));
      const image = new Image();
      image.src = `data:image/png;base64,${png}`;
      await image.decode();
      const canvas = document.createElement('canvas');
      [canvas.width, canvas.height] = [image.width, image.height];
      const ctx = canvas.getContext('2d');
      ctx.drawImage(image, 0, 0);
      const [r, g] = ctx.getImageData(2, 40, 1, 1).data;
      return {painted: r > 200 && g < 50, boxes: boxes.map(({rect, border, borderColor}) => ({rect, border, borderColor}))};
    }, png);
  } finally {
    await page.close();
  }
}

test("a pseudo-element's outline is recorded as the ring it paints", async () => {
  assert.deepEqual(await outlined(''), {
    painted: true,
    boxes: [{rect: [0, 0, 100, 40], border: [2, 2, 2, 2], borderColor: '#FF0000FF'}],
  });
});

for (const [name, styles] of Object.entries({
  'without a style': 'outline-style:none',
  'that is transparent': 'outline-color:transparent',
  'of a hidden pseudo-element': 'visibility:hidden',
})) {
  test(`an outline ${name} records nothing`, async () => {
    assert.deepEqual(await outlined(styles), {painted: false, boxes: []});
  });
}

// The boxes recorded for a red element of these styles, whether the
// screenshot has red near its top left corner, and the window's height.
async function filled(styles) {
  const page = await browser.newPage();
  try {
    await page.setContent(
      `<!doctype html><body style="margin:0;background:#fff"><div id="case"><div style="width:100px;height:40px;background:#f00;${styles}"></div></div></body>`,
    );
    await page.addScriptTag({content: script});
    const png = await page.screenshot({encoding: 'base64', clip: {x: 0, y: 0, ...SIZE}});
    return await page.evaluate(async png => {
      const {boxes} = parity.extractCase(document.getElementById('case'));
      const image = new Image();
      image.src = `data:image/png;base64,${png}`;
      await image.decode();
      const canvas = document.createElement('canvas');
      [canvas.width, canvas.height] = [image.width, image.height];
      const ctx = canvas.getContext('2d');
      ctx.drawImage(image, 0, 0);
      const [r, g] = ctx.getImageData(4, 4, 1, 1).data;
      return {painted: r > 100 && g < 200, rects: boxes.map(({rect}) => rect), height: innerHeight};
    }, png);
  } finally {
    await page.close();
  }
}

for (const [name, [styles, painted]] of Object.entries({
  'a transparent mask hides an element': ['mask-image:linear-gradient(transparent,transparent)', false],
  'a mask with an opaque end does not': ['mask-image:linear-gradient(black,transparent)', true],
  'nor does one with a second layer': [
    'mask-image:linear-gradient(transparent,transparent),linear-gradient(black,black)',
    true,
  ],
})) {
  test(name, async () => {
    const shown = await filled(styles);
    assert.equal(shown.painted, painted);
    assert.equal(shown.rects.length, painted ? 1 : 0);
  });
}

test('the window cuts a fixed box, not one the page scrolls to', async () => {
  const {rects: [fixed], height} = await filled('position:fixed;top:0;height:5000px');
  assert.deepEqual(fixed, [0, 0, 100, height]);
  const {rects: [flowing]} = await filled('height:5000px');
  assert.deepEqual(flowing, [0, 0, 100, 5000]);
});

test('Chrome fills more of a plain row than of one whose cells clip', async () => {
  // So the cases above tell the two apart by their pixels.
  const plain = await compare(table({cells: ['', '', '']}));
  const clipped = await compare(table({cells: [CLIPS, CLIPS, CLIPS]}));
  assert.ok(plain.fill > clipped.fill);
  assert.equal(plain.divider, clipped.divider);
});
