// The pinned Chrome that parity captures and the token exporter's `Intl`
// data both come from, downloaded on first use; $CHROME overrides it.

import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath} from 'node:url';

import {Browser, computeExecutablePath, install, uninstall} from '@puppeteer/browsers';
import puppeteer from 'puppeteer-core';

const HERE = path.dirname(fileURLToPath(import.meta.url));

// Chrome for Testing build every capture uses. Layout rounding and text
// rasterization move between Chrome releases, so a capture is only
// comparable with one from the same build. Its `Intl` data is what the
// exported date formats follow.
export const CHROME_BUILD = '158.0.8127.88';

export async function chrome() {
  if (process.env.CHROME) {
    console.error(`parity-web: using $CHROME (${process.env.CHROME}) instead of the pinned Chrome ${CHROME_BUILD}`);
    return {executablePath: process.env.CHROME, headless: true};
  }
  const options = {
    // Full Chrome, not chrome-headless-shell: the shell has other default
    // fonts, such as its `monospace`.
    browser: Browser.CHROME,
    buildId: CHROME_BUILD,
    cacheDir: path.resolve(HERE, '../../target/parity-chrome'),
  };
  const executablePath = computeExecutablePath(options);
  if (!fs.existsSync(executablePath)) {
    console.error(`parity-web: downloading Chrome ${CHROME_BUILD} into ${options.cacheDir}`);
    // An interrupted download, or CI's Rust cache, which keeps target's
    // directories without their files, leaves a folder `install` refuses.
    await uninstall(options);
    await install(options);
  }
  return {executablePath, headless: true};
}

export {puppeteer};

/**
 * `fn(arg)` evaluated in a blank page of the pinned Chrome, after the
 * JavaScript of `script`, if any.
 */
export async function evaluateInChrome(fn, arg, script) {
  const browser = await puppeteer.launch(await chrome());
  try {
    const page = await browser.newPage();
    if (script) await page.addScriptTag({content: script});
    return await page.evaluate(fn, arg);
  } finally {
    await browser.close();
  }
}

// `node chrome.mjs` only downloads it.
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  await chrome();
}
