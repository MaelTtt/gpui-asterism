// Screenshots of the page, for run.mjs.

import fs from 'node:fs';

// How many screenshots of one clip Chrome gets to give two alike.
const MAX_SHOTS = 6;
// The tallest viewport, in CSS pixels, before the page scrolls to the clip.
const MAX_VIEW_HEIGHT = 4000;

const frames = page =>
  page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));

// A screenshot of `clip`, in page coordinates.
//
// Chrome can be asked for more than the viewport shows. It then enlarges the
// page for that one frame, and once in thousands copies it before a layer that
// was out of view is painted: the end of the page, the inside of a scroller, a
// spinner. The next screenshot enlarges it again and can lack the same layer.
// So the viewport grows to hold the clip first, and stays so until two
// screenshots in a row are the same.
export async function screenshot(page, file, clip) {
  const view = await page.evaluate(() => ({width: innerWidth, height: innerHeight, x: scrollX, y: scrollY}));
  const [left, top] = [Math.round(clip.x), Math.round(clip.y)];
  const [right, bottom] = [Math.round(clip.x + clip.width), Math.round(clip.y + clip.height)];
  const wide = left < view.x || right > view.x + view.width;
  const shoot = () =>
    page.screenshot({clip, captureBeyondViewport: wide, optimizeForSpeed: true}).catch(e => {
      throw new Error(`screenshot of ${JSON.stringify(clip)} failed: ${e.message}`);
    });
  if (!wide && top >= view.y && bottom <= view.y + view.height) {
    fs.writeFileSync(file, await shoot());
    return;
  }

  // Scrolled only when it must be: what is under the pointer stays there.
  const stays = top >= view.y && bottom - view.y <= MAX_VIEW_HEIGHT;
  const from = stays ? view.y : Math.floor(clip.y);
  const viewport = page.viewport();
  // Hovering an element can scroll the page by half a pixel at 2x, and Chrome
  // takes whole viewport heights only.
  await page.setViewport({...viewport, height: Math.max(view.height, Math.ceil(clip.y + clip.height - from))});
  try {
    if (!stays) await page.evaluate((x, y) => scrollTo(x, y), view.x, from);
    await frames(page);
    let shot = await shoot();
    for (let shots = 1, settled = false; !settled; shots++) {
      if (shots === MAX_SHOTS) {
        throw new Error(`no two of ${MAX_SHOTS} screenshots of ${JSON.stringify(clip)} in a row are the same`);
      }
      await frames(page);
      const next = await shoot();
      settled = Buffer.compare(shot, next) === 0;
      shot = next;
    }
    fs.writeFileSync(file, shot);
  } finally {
    await page.setViewport(viewport);
    await page.evaluate((x, y) => scrollTo(x, y), view.x, view.y);
  }
}
