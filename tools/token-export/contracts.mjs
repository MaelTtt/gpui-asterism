/**
 * Astryx's component contracts: each component's documented props (name,
 * TypeScript type, default, whether required, first sentence of its
 * description) and its theme targets, read from the `docs` export of every
 * `*.doc.mjs` that the pinned `@astryxdesign/core` ships. The parity
 * mappings and `cargo xtask astryx` read the result.
 *
 * A doc documents one component (`docs.props`), a group of them
 * (`docs.components`, each with its own props, as Popover's does) or both, as
 * NavHeadingMenu's documents its item. A group's
 * theme targets are the doc's; they belong to the component the doc is named
 * after unless a component lists its own. A component with a doc of its own
 * (LinkProvider) is read from that doc, not from a group that lists it too.
 */

import fs from 'node:fs';
import path from 'node:path';
import {pathToFileURL} from 'node:url';

const firstSentence = text => {
  const s = String(text ?? '').replace(/\s+/g, ' ').trim();
  const end = s.search(/(?<!\b(?:e\.g|i\.e|etc|vs))\.(\s|$)/);
  return end === -1 ? s : s.slice(0, end + 1);
};

export async function contracts(coreDir) {
  const src = path.join(coreDir, 'src');
  const files = [];
  const walk = dir => {
    for (const entry of fs.readdirSync(dir, {withFileTypes: true})) {
      const p = path.join(dir, entry.name);
      if (entry.isDirectory()) walk(p);
      else if (entry.name.endsWith('.doc.mjs')) files.push(p);
    }
  };
  walk(src);
  files.sort();
  const components = {};
  const loaded = [];
  for (const file of files) {
    const {docs} = await import(pathToFileURL(file).href);
    if (docs?.name) loaded.push({file, docs});
  }
  const ownDocs = new Set(loaded.filter(({docs}) => Array.isArray(docs.props)).map(({docs}) => docs.name));
  // A hook a group documents (Resizable's useResizable) is no component.
  const isComponent = c => /^[A-Z]/.test(c?.name ?? '') && Array.isArray(c.props);
  for (const {file, docs} of loaded) {
    const documented = [
      ...(Array.isArray(docs.props) ? [docs] : []),
      ...(docs.components ?? []).filter(c => isComponent(c) && !ownDocs.has(c.name)),
    ];
    for (const component of documented) {
      if (components[component.name]) throw new Error(`${component.name} is documented twice`);
      const theming = component.theming ?? (component.name === docs.name ? docs.theming : undefined);
      components[component.name] = {
        source: path.relative(src, path.dirname(file)).split(path.sep).join('/'),
        props: component.props.map(p => ({
          name: p.name,
          type: p.type,
          ...(p.default === undefined ? {} : {default: String(p.default)}),
          ...(p.required ? {required: true} : {}),
          description: firstSentence(p.description),
        })),
        themeTargets: (theming?.targets ?? []).map(t => ({
          name: t.className.replace(/^astryx-/, ''),
          ...(t.visualProps?.length ? {props: t.visualProps} : {}),
          ...(t.states?.length ? {states: t.states} : {}),
        })),
      };
    }
  }
  return Object.fromEntries(Object.entries(components).sort(([a], [b]) => a.localeCompare(b, 'en')));
}
