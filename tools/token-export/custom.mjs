/**
 * Loads one theme from an app's own theme file, for `export.mjs --theme`.
 *
 * esbuild bundles the file, so it can be TypeScript or JSX and import other
 * files and icon packages. Astryx and React come from this exporter's
 * pinned packages wherever the file lives: the theme resolves with the
 * version the Rust components are ported from, and an app needs no
 * `node_modules` for a theme that imports nothing else.
 */

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import * as esbuild from 'esbuild';

const pinnedPackages = {
  name: 'pinned-packages',
  setup(build) {
    build.onResolve({filter: /^(@astryxdesign\/|react(-dom)?($|\/))/}, ({path: name, kind}) => {
      let url;
      try {
        url = import.meta.resolve(name);
      } catch {
        // A theme package of the app's own, under Astryx's scope.
        return undefined;
      }
      // `require` takes a path, `import` a URL (on Windows, only a URL).
      return {path: kind === 'require-call' ? fileURLToPath(url) : url, external: true};
    });
  },
};

async function importBundled(file) {
  const {outputFiles} = await esbuild.build({
    entryPoints: [file],
    bundle: true,
    write: false,
    outdir: path.dirname(file),
    outExtension: {'.js': '.mjs'},
    platform: 'node',
    format: 'esm',
    // Icon packages list an ES module build beside a CommonJS one.
    mainFields: ['module', 'main'],
    jsx: 'automatic',
    // A theme file may import its fonts' CSS, which the web build reads.
    loader: {'.css': 'empty'},
    // What a bundled CommonJS package requires React with.
    banner: {js: "import {createRequire as __createRequire} from 'node:module'; const require = __createRequire(import.meta.url);"},
    // The error it throws says it all.
    logLevel: 'silent',
    plugins: [pinnedPackages],
  });
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'astryx-theme-'));
  try {
    const bundle = path.join(dir, 'theme.mjs');
    fs.writeFileSync(bundle, outputFiles[0].contents);
    return await import(pathToFileURL(bundle).href);
  } finally {
    fs.rmSync(dir, {recursive: true, force: true});
  }
}

// `isDefinedTheme` accepts any object with a name and tokens, so a syntax
// theme or `defineTheme`'s own input passes it.
const isTheme = value =>
  typeof value === 'object' && value !== null && 'tokens' in value && ('__axes' in value || value.__built === true);

/**
 * The theme `source` names: a file, or `file#export` when it exports several.
 */
export async function loadTheme(source) {
  const at = source.lastIndexOf('#');
  const [file, wanted] = at === -1 ? [source, undefined] : [source.slice(0, at), source.slice(at + 1)];
  if (!fs.existsSync(file)) throw new Error(`${file} does not exist`);
  const module = await importBundled(file);
  const name = path.basename(file);
  if (wanted !== undefined) {
    if (!(wanted in module)) {
      throw new Error(`${name} does not export ${wanted}; it exports ${Object.keys(module).join(', ') || 'nothing'}`);
    }
    if (!isTheme(module[wanted])) throw new Error(`${name}: ${wanted} is not a theme made by defineTheme()`);
    return module[wanted];
  }
  // One theme often has two names: its own and `default`.
  const themes = new Map();
  for (const [key, value] of Object.entries(module)) {
    if (isTheme(value) && (!themes.has(value) || themes.get(value) === 'default')) themes.set(value, key);
  }
  if (themes.size === 0) throw new Error(`${name} exports no theme made by defineTheme()`);
  if (themes.size > 1) {
    throw new Error(`${name} exports several themes; name one, as in ${name}#${[...themes.values()][0]} (${[...themes.values()].join(', ')})`);
  }
  return [...themes.keys()][0];
}
