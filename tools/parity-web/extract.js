// Records what one parity case paints, in the shared parity format: CSS
// pixels relative to the case root's top-left corner, colors as #RRGGBBAA
// with every ancestor's opacity folded into the alpha. The GPUI side writes
// the same format from its scene; see crates/parity.

const canvas = document.createElement('canvas');
canvas.width = canvas.height = 1;
const ctx = canvas.getContext('2d', {willReadFrequently: true});
const textCtx = document.createElement('canvas').getContext('2d');

const hex2 = n => Math.round(Math.min(255, Math.max(0, n))).toString(16).padStart(2, '0');

// Any CSS color (rgb, oklch, color(), color-mix...) to sRGB bytes, the
// browser doing the conversion. Exact for rgb()/rgba(), which Chrome uses
// for every sRGB color.
function rgba(css) {
  const m = /^rgba?\(\s*([\d.]+)[,\s]+([\d.]+)[,\s]+([\d.]+)(?:\s*[,/]\s*([\d.]+%?))?\s*\)$/.exec(css);
  if (m) {
    let a = m[4] == null ? 1 : m[4].endsWith('%') ? parseFloat(m[4]) / 100 : parseFloat(m[4]);
    return [+m[1], +m[2], +m[3], a];
  }
  if (css === 'transparent') return [0, 0, 0, 0];
  ctx.clearRect(0, 0, 1, 1);
  ctx.fillStyle = '#00000000';
  ctx.fillStyle = css;
  ctx.fillRect(0, 0, 1, 1);
  const [r, g, b, a] = ctx.getImageData(0, 0, 1, 1).data;
  return [r, g, b, a / 255];
}

const color = (css, opacity) => withOpacity(rgba(css), opacity);

function splitTopLevel(value) {
  const parts = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i <= value.length; i++) {
    const ch = value[i];
    if (ch === '(') depth++;
    else if (ch === ')') depth--;
    else if ((ch === ',' && depth === 0) || i === value.length) {
      parts.push(value.slice(start, i).trim());
      start = i + 1;
    }
  }
  return parts;
}

function over(top, bottom) {
  const a = top[3] + bottom[3] * (1 - top[3]);
  if (a <= 0) return [0, 0, 0, 0];
  const mix = i => (top[i] * top[3] + bottom[i] * bottom[3] * (1 - top[3])) / a;
  return [mix(0), mix(1), mix(2), a];
}

// A one-layer `linear-gradient` with two stops as
// `linear-gradient(<angle>deg, #RRGGBBAA <stop>%, #RRGGBBAA <stop>%)`, faded
// with `opacity`: the form the GPUI capture writes, so the comparator can
// read both. Other images are returned as they are.
const SIDES = {'to top': 0, 'to right': 90, 'to bottom': 180, 'to left': 270};
function canonicalGradient(image, opacity) {
  const layers = splitTopLevel(image);
  const m = layers.length === 1 && /^linear-gradient\((.*)\)$/s.exec(layers[0]);
  if (!m) return image;
  const args = splitTopLevel(m[1]);
  let angle = 180;
  if (args[0] in SIDES) angle = SIDES[args.shift()];
  else if (/^-?[\d.]+deg$/.test(args[0])) angle = parseFloat(args.shift());
  if (args.length !== 2) return image;
  const stops = args.map((arg, i) => {
    const s = /^(.*?)(?:\s+(-?[\d.]+)%)?$/s.exec(arg);
    return [withOpacity(rgba(s[1]), opacity) ?? '#00000000', s[2] == null ? i * 100 : parseFloat(s[2])];
  });
  return `linear-gradient(${Math.round(((angle % 360) + 360) % 360)}deg, ${stops.map(([c, p]) => `${c} ${Math.round(p)}%`).join(', ')})`;
}

// Whether background layer `i` of `cs` paints only under the box's bottom
// border: a strip no taller than the border (none at all without one), at
// the bottom of the border box. A pinned Table cell's `::before` lays its opaque base there, under
// the divider it draws, while its own color (the row's overlay) fills the
// rest; the border is recorded over it.
function underBottomBorder(cs, i) {
  const pick = value => {
    const all = splitTopLevel(value);
    return all[i % all.length];
  };
  const size = pick(cs.backgroundSize).split(/\s+/);
  const position = pick(cs.backgroundPosition).split(/\s+/);
  const border = parseFloat(cs.borderBottomWidth) || 0;
  return (
    pick(cs.backgroundOrigin) === 'border-box' &&
    size.length === 2 &&
    size[1].endsWith('px') &&
    parseFloat(size[1]) <= border &&
    position[1] === '100%'
  );
}

// Astryx paints hover and pressed overlays as a one-color gradient over the
// fill; GPUI draws the composited color, so flatten those to one color.
function flatBackground(cs) {
  const base = rgba(cs.backgroundColor);
  const image = cs.backgroundImage;
  if (!image || image === 'none') return {color: base, gradient: null};
  const layers = splitTopLevel(image)
    .map((layer, i) => [layer, i])
    .filter(([, i]) => !underBottomBorder(cs, i))
    .map(([layer]) => layer);
  if (!layers.length) return {color: base, gradient: null};
  let color = base;
  for (const layer of layers.reverse()) {
    const m = /^linear-gradient\((.*)\)$/s.exec(layer);
    if (!m) return {color: base, gradient: image};
    const args = splitTopLevel(m[1]).filter(a => !/^(to\s|[-\d.]+(deg|turn|rad))/.test(a));
    const colors = [...new Set(args.map(a => a.replace(/\s+[-\d.]+(%|px)(\s+[-\d.]+(%|px))?$/, '')))];
    if (colors.length !== 1) return {color: base, gradient: image};
    color = over(rgba(colors[0]), color);
  }
  return {color, gradient: null};
}

function withOpacity([r, g, b, a], opacity) {
  const alpha = a * opacity;
  if (alpha <= 0) return null;
  return `#${hex2(r)}${hex2(g)}${hex2(b)}${hex2(alpha * 255)}`.toUpperCase();
}

const px = v => parseFloat(v) || 0;
const round = v => Math.round(v * 100) / 100;
const rectOf = (r, o) => [round(r.left - o.x), round(r.top - o.y), round(r.width), round(r.height)];

// The horizontal span of the text a decoration on `el` draws under: Chrome
// propagates it to in-flow text, not into atomic inlines (an inline-block, an
// icon) or out-of-flow boxes, so an icon beside the text gets no line. The
// element's own rows are kept; where the line sits in them is not measured.
function decorationRect(el, r) {
  const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  let left = Infinity;
  let right = -Infinity;
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (!node.textContent.trim()) continue;
    let skip = false;
    for (let p = node.parentElement; p && p !== el; p = p.parentElement) {
      const cs = getComputedStyle(p);
      if (/^inline-(block|flex|grid|table)$/.test(cs.display) || cs.position === 'absolute' || cs.position === 'fixed') {
        skip = true;
        break;
      }
    }
    if (skip) continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    for (const box of range.getClientRects()) {
      if (box.width <= 0) continue;
      left = Math.min(left, box.left);
      right = Math.max(right, box.right);
    }
  }
  // Text overflowing the element (a truncated line) is clipped with it.
  left = Math.max(left, r.left);
  right = Math.min(right, r.right);
  if (!(right > left)) return r;
  return {left, top: r.top, width: right - left, height: r.height};
}

// The area an SVG's shapes paint: each shape's geometry grown by half its
// stroke, which is exact for round caps and joins. GPUI reports a path by the
// outline it fills, not by its icon's box.
function svgInk(svg, box, shapes = svgShapes(svg)) {
  const view = svg.viewBox?.baseVal;
  const scale = view && view.width > 0 ? box.width / view.width : 1;
  let ink = null;
  for (const shape of shapes) {
    const cs = getComputedStyle(shape);
    const stroked = cs.stroke && cs.stroke !== 'none';
    const b = (stroked && dashedBounds(shape, cs)) || shape.getBoundingClientRect();
    const grow = stroked ? (parseFloat(cs.strokeWidth) || 0) * scale / 2 : 0;
    const [left, top, right, bottom] = [b.left - grow, b.top - grow, b.right + grow, b.bottom + grow];
    ink = ink
      ? {left: Math.min(ink.left, left), top: Math.min(ink.top, top), right: Math.max(ink.right, right), bottom: Math.max(ink.bottom, bottom)}
      : {left, top, right, bottom};
  }
  if (!ink) return box;
  return {left: ink.left, top: ink.top, width: ink.right - ink.left, height: ink.bottom - ink.top};
}

// An SVG's shown shapes.
function svgShapes(svg) {
  return [...svg.querySelectorAll('path, line, polyline, polygon, circle, ellipse, rect')].filter(shape => {
    const cs = getComputedStyle(shape);
    return cs.display !== 'none' && cs.visibility === 'visible';
  });
}

// A shape's paint, its stroke else its fill, with that paint's own opacity:
// null when it paints neither, `undefined` for a paint that is not a plain
// color (a gradient).
function shapePaint(shape, opacity) {
  const s = getComputedStyle(shape);
  const [paint, alpha] = s.stroke && s.stroke !== 'none'
    ? [s.stroke, parseFloat(s.strokeOpacity)]
    : [s.fill, parseFloat(s.fillOpacity)];
  if (!paint || paint === 'none') return null;
  if (paint.startsWith('url(')) return undefined;
  return color(paint, opacity * (Number.isFinite(alpha) ? alpha : 1));
}

// The inks an SVG paints: one, or one per color when its shapes paint in
// more than one plain color, as GPUI paints a path in a single color (a
// Stepper's completed check: a disc with a check stroked over it in the
// surface color).
function svgInks(svg, box, cs, opacity) {
  const shapes = svgShapes(svg);
  const groups = new Map();
  for (const shape of shapes) {
    const paint = shapePaint(shape, opacity);
    if (paint === undefined) {
      groups.clear();
      break;
    }
    if (paint === null) continue;
    groups.set(paint, [...(groups.get(paint) ?? []), shape]);
  }
  if (groups.size > 1) {
    return [...groups].map(([paint, group]) => ({rect: svgInk(svg, box, group), color: paint}));
  }
  return [{rect: svgInk(svg, box, shapes), color: svgPaint(svg, cs, opacity)}];
}
// What a dashed stroke paints is its dashes, not the shape's whole outline
// (a Spinner's arc is a dash of a circle): the bounds, on screen, of points
// sampled along each dash. `null` for a solid stroke.
function dashedBounds(shape, cs) {
  if (!cs.strokeDasharray || cs.strokeDasharray === 'none' || typeof shape.getTotalLength !== 'function') return null;
  const pattern = cs.strokeDasharray.split(/[\s,]+/).map(parseFloat).filter(Number.isFinite);
  const dashes = pattern.length % 2 ? [...pattern, ...pattern] : pattern;
  const period = dashes.reduce((sum, v) => sum + v, 0);
  if (!(period > 0)) return null;
  const total = shape.getTotalLength();
  const ctm = shape.getScreenCTM();
  if (!ctm) return null;
  const offset = ((parseFloat(cs.strokeDashoffset) || 0) % period + period) % period;
  let bounds = null;
  const add = length => {
    const p = shape.getPointAtLength(length);
    const s = new DOMPoint(p.x, p.y).matrixTransform(ctm);
    bounds = bounds
      ? {left: Math.min(bounds.left, s.x), top: Math.min(bounds.top, s.y), right: Math.max(bounds.right, s.x), bottom: Math.max(bounds.bottom, s.y)}
      : {left: s.x, top: s.y, right: s.x, bottom: s.y};
  };
  for (let at = -offset; at < total; ) {
    for (let k = 0; k < dashes.length && at < total; k++) {
      const end = at + dashes[k];
      if (k % 2 === 0 && end > 0) {
        const [from, to] = [Math.max(at, 0), Math.min(end, total)];
        const steps = Math.max(1, Math.ceil((to - from) / 0.25));
        for (let i = 0; i <= steps; i++) add(from + ((to - from) * i) / steps);
      }
      at = end;
    }
  }
  return bounds;
}

// The color an SVG paints: its first painted shape's stroke, else its fill,
// with that paint's own opacity; the SVG's text color when the paint is not
// a plain color (a gradient).
function svgPaint(svg, cs, opacity) {
  for (const shape of svg.querySelectorAll('path, line, polyline, polygon, circle, ellipse, rect')) {
    const s = getComputedStyle(shape);
    if (s.display === 'none' || s.visibility !== 'visible') continue;
    const [paint, alpha] = s.stroke && s.stroke !== 'none'
      ? [s.stroke, parseFloat(s.strokeOpacity)]
      : [s.fill, parseFloat(s.fillOpacity)];
    if (!paint || paint === 'none') continue;
    if (paint.startsWith('url(')) break;
    return color(paint, opacity * (Number.isFinite(alpha) ? alpha : 1));
  }
  return color(cs.color, opacity);
}

function describe(el) {
  const cls = typeof el.className === 'string' ? el.className.trim().split(/\s+/).find(c => c.startsWith('xds-')) : null;
  return `<${el.tagName.toLowerCase()}${cls ? `.${cls}` : ''}>`;
}

// CSS shrinks all radii by one factor when adjacent ones overlap.
function radii(cs, w, h) {
  const one = v => {
    const first = v.split(' ')[0];
    return first.endsWith('%') ? (parseFloat(first) / 100) * Math.min(w, h) : px(first);
  };
  const r = [
    one(cs.borderTopLeftRadius),
    one(cs.borderTopRightRadius),
    one(cs.borderBottomRightRadius),
    one(cs.borderBottomLeftRadius),
  ];
  const fit = (side, a, b) => (a + b > 0 ? side / (a + b) : Infinity);
  const f = Math.min(1, fit(w, r[0], r[1]), fit(w, r[3], r[2]), fit(h, r[0], r[3]), fit(h, r[1], r[2]));
  return r.map(v => round(v * f));
}

// The styles of one line's part of an inline box that wraps: under
// `box-decoration-break: slice`, only its first part has the start side's
// border and corners, and only its last the end side's.
function sliced(cs, first, last) {
  if (cs.boxDecorationBreak === 'clone' || cs.webkitBoxDecorationBreak === 'clone') return cs;
  const cut = {
    ...(first ? {} : {borderLeftWidth: '0px', borderTopLeftRadius: '0px', borderBottomLeftRadius: '0px'}),
    ...(last ? {} : {borderRightWidth: '0px', borderTopRightRadius: '0px', borderBottomRightRadius: '0px'}),
  };
  return new Proxy(cs, {get: (target, key) => cut[key] ?? target[key]});
}

// Splits a computed box-shadow list into layers.
function shadowLayers(value) {
  if (!value || value === 'none') return [];
  return splitTopLevel(value).map(layer => {
    let colorText = null;
    let rest = layer;
    const fn = /[a-z-]+\([^()]*(?:\([^()]*\)[^()]*)*\)/i.exec(layer);
    if (fn) {
      colorText = fn[0];
      rest = layer.replace(fn[0], ' ');
    } else {
      const word = rest.split(/\s+/).find(t => /^[a-z#]/i.test(t) && t !== 'inset');
      colorText = word ?? 'currentcolor';
      rest = rest.replace(word ?? '', ' ');
    }
    const inset = /\binset\b/.test(rest);
    const lengths = rest.replace('inset', ' ').trim().split(/\s+/).filter(Boolean).map(px);
    const [x = 0, y = 0, blur = 0, spread = 0] = lengths;
    return {colorText, x, y, blur, spread, inset};
  });
}

function fullyClipped(cs) {
  if (cs.clipPath && cs.clipPath !== 'none' && /inset\(\s*50%/.test(cs.clipPath)) return true;
  if (cs.clip && /rect\(\s*0(px)?[,\s]+0(px)?[,\s]+0(px)?[,\s]+0(px)?\s*\)/.test(cs.clip)) return true;
  return false;
}

const intersects = (a, b) =>
  b == null || (a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top);

// The parts of `r`, a box on the page, that a sideways `linear-gradient`
// mask makes fully transparent: from an edge to its last transparent stop
// (`rgba(0, 0, 0, 0) 5px`, `... calc(100% - 5px)`). Other masks report none.
function transparentBands(image, r) {
  const m = /^linear-gradient\(to (right|left), (.*)\)$/.exec(image);
  if (!m) return [];
  const width = r.right - r.left;
  const at = text => {
    let v;
    if ((v = /^(-?[\d.]+)px$/.exec(text))) return +v[1];
    if ((v = /^(-?[\d.]+)%$/.exec(text))) return (width * v[1]) / 100;
    if ((v = /^calc\(100% - ([\d.]+)px\)$/.exec(text))) return width - v[1];
    return null;
  };
  const stops = splitTopLevel(m[2]).map(stop => {
    const parts = /^(.*?)\s+(calc\(.*\)|-?[\d.]+(?:px|%))$/.exec(stop);
    return parts ? {clear: rgba(parts[1])[3] === 0, at: at(parts[2])} : {at: null};
  });
  if (stops.some(s => s.at == null)) return [];
  const bands = [];
  const lead = stops.findIndex(s => !s.clear);
  if (lead > 0) bands.push([0, stops[lead - 1].at]);
  const trail = stops.length - 1 - [...stops].reverse().findIndex(s => !s.clear);
  if (lead !== -1 && trail < stops.length - 1) bands.push([stops[trail + 1].at, width]);
  return bands
    .map(([from, to]) => (m[1] === 'right' ? [from, to] : [width - to, width - from]))
    .filter(([from, to]) => to > from)
    .map(([from, to]) => ({left: r.left + from, top: r.top, right: r.left + to, bottom: r.bottom}));
}

// Whether more than `least` of `a` lies inside `b` on each axis.
function showsInside(a, b, least) {
  if (b == null) return true;
  const shown = intersect(a, b);
  return shown.right - shown.left > least && shown.bottom - shown.top > least;
}

function intersect(a, b) {
  if (b == null) return a;
  return {
    left: Math.max(a.left, b.left),
    top: Math.max(a.top, b.top),
    right: Math.min(a.right, b.right),
    bottom: Math.min(a.bottom, b.bottom),
  };
}

// The widths of `border`, a box's at `r`, that show inside `shown`, the part
// of the box its clip lets show: a side the clip cuts into loses that much,
// as GPUI's scene keeps only the border strips that show.
function visibleBorder([top, right, bottom, left], r, shown) {
  const keep = (w, cut) => round(Math.max(0, w - Math.max(0, cut)));
  return [
    keep(top, shown.top - r.top),
    keep(right, r.right - shown.right),
    keep(bottom, r.bottom - shown.bottom),
    keep(left, shown.left - r.left),
  ];
}

function transformed(ch, transform) {
  if (transform === 'uppercase') return ch.toUpperCase();
  if (transform === 'lowercase') return ch.toLowerCase();
  return ch;
}

// An open popover or modal dialog paints in the top layer: over the page,
// after it, and out of reach of its ancestors' clips and opacity.
const inTopLayer = el => el.matches(':popover-open, dialog:modal');

// Chrome exposes no box or glyphs for a pseudo-element's text, such as a
// list counter. While the walk reads its element, a span with the
// pseudo-element's computed style and text stands in for it, and the
// pseudo-element is switched off, so the layout does not change.
const MATERIALIZED = 'data-parity-pseudo';
let materializedStyle = null;
// The element each stand-in span draws a pseudo-element of.
const standInFor = new WeakMap();

// The text a computed `content` value draws, or null when it uses what the
// walk cannot resolve (an image, `attr()`, `counters()`, a counter style
// `counterText` does not know). Alternative text after a top-level `/` is not drawn.
function pseudoText(el, content) {
  let text = '';
  let i = 0;
  while (i < content.length) {
    const ch = content[i];
    if (/\s/.test(ch)) {
      i++;
    } else if (ch === '/') {
      break;
    } else if (ch === '"' || ch === "'") {
      let j = i + 1;
      while (j < content.length && content[j] !== ch) {
        if (content[j] === '\\') {
          const hex = /^[0-9a-fA-F]{1,6}\s?/.exec(content.slice(j + 1));
          if (hex) {
            text += String.fromCodePoint(parseInt(hex[0], 16));
            j += 1 + hex[0].length;
            continue;
          }
          j++;
        }
        text += content[j];
        j++;
      }
      i = j + 1;
    } else {
      const m = /^counter\(\s*([\w-]+)\s*(?:,\s*([\w-]+)\s*)?\)/.exec(content.slice(i));
      if (!m) return null;
      const value = counterValue(el, m[1]);
      const counted = value == null ? null : counterText(value, m[2] ?? 'decimal');
      if (counted == null) return null;
      text += counted;
      i += m[0].length;
    }
  }
  return text;
}

// `value` in a CSS counter style, or null for one not read here. A value
// out of a style's range is decimal.
function counterText(value, style) {
  if (style === 'decimal') return String(value);
  if (style === 'lower-alpha') {
    let letters = '';
    for (let n = value; n > 0; n = Math.floor((n - 1) / 26)) letters = String.fromCharCode(97 + ((n - 1) % 26)) + letters;
    return letters || String(value);
  }
  if (style === 'lower-roman') {
    if (value < 1 || value > 3999) return String(value);
    const digits = [[1000, 'm'], [900, 'cm'], [500, 'd'], [400, 'cd'], [100, 'c'], [90, 'xc'], [50, 'l'], [40, 'xl'], [10, 'x'], [9, 'ix'], [5, 'v'], [4, 'iv'], [1, 'i']];
    let text = '';
    for (const [worth, digit] of digits) {
      for (; value >= worth; value -= worth) text += digit;
    }
    return text;
  }
  return null;
}

// `counter-reset`, `counter-set` or `counter-increment` as [name, value]
// pairs, each value defaulting to `fallback`.
function counterPairs(value, fallback) {
  if (!value || value === 'none') return [];
  const tokens = value.trim().split(/\s+/);
  const pairs = [];
  for (let i = 0; i < tokens.length; i++) {
    const n = Number(tokens[i + 1]);
    if (tokens[i + 1] != null && Number.isInteger(n)) {
      pairs.push([tokens[i], n]);
      i++;
    } else {
      pairs.push([tokens[i], fallback]);
    }
  }
  return pairs;
}

// The value counter `name` has at `el`'s pseudo-elements, by CSS 2's
// scoping: a counter reset on an element counts on through that element,
// its following siblings and their descendants.
function counterValue(el, name) {
  const counters = [];
  const walker = document.createTreeWalker(document.documentElement, NodeFilter.SHOW_ELEMENT);
  for (let node = walker.currentNode; node; node = walker.nextNode()) {
    while (counters.length && !(counters.at(-1).owner.parentElement?.contains(node) ?? false)) counters.pop();
    const cs = getComputedStyle(node);
    for (const [n, v] of counterPairs(cs.counterReset, 0)) {
      if (n === name) counters.push({owner: node, value: v});
    }
    for (const [n, v] of counterPairs(cs.counterSet, 0)) {
      if (n !== name) continue;
      if (!counters.length) counters.push({owner: node, value: 0});
      counters.at(-1).value = v;
    }
    for (const [n, v] of counterPairs(cs.counterIncrement, 1)) {
      if (n !== name) continue;
      if (!counters.length) counters.push({owner: node, value: 0});
      counters.at(-1).value += v;
    }
    if (node === el) return counters.length ? counters.at(-1).value : 0;
  }
  return null;
}

// Whether an empty-content pseudo-element paints a box of its own.
function pseudoPaints(ps) {
  return (
    (ps.backgroundColor && ps.backgroundColor !== 'rgba(0, 0, 0, 0)' && ps.backgroundColor !== 'transparent') ||
    (ps.backgroundImage && ps.backgroundImage !== 'none') ||
    (ps.boxShadow && ps.boxShadow !== 'none') ||
    ([ps.borderTopWidth, ps.borderRightWidth, ps.borderBottomWidth, ps.borderLeftWidth].some(w => parseFloat(w) > 0) &&
      ps.borderTopStyle !== 'none')
  );
}

// Puts a span in for `el`'s pseudo-element when it draws text, or when it
// paints a box in flow (a reorder handle's lines), whose place only layout
// knows; returns the undo, or null when there is nothing to stand in for.
function materializePseudo(el, pseudo) {
  if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement || el instanceof HTMLImageElement) return null;
  const ps = getComputedStyle(el, pseudo);
  const content = ps.content;
  if (content === 'none' || content === 'normal' || ps.display === 'none') return null;
  const empty = content === '""' || content === "''";
  const inFlow = ps.position !== 'absolute' && ps.position !== 'fixed';
  if (empty && !(inFlow && pseudoPaints(ps))) return null;
  const text = empty ? '' : pseudoText(el, content);
  if (text == null) return null;
  if (!materializedStyle) {
    materializedStyle = document.createElement('style');
    materializedStyle.textContent = `[${MATERIALIZED}~="before"]::before,[${MATERIALIZED}~="after"]::after{content:none!important}`;
    document.head.appendChild(materializedStyle);
  }
  const span = document.createElement('span');
  for (const prop of ps) {
    if (prop !== 'content') span.style.setProperty(prop, ps.getPropertyValue(prop));
  }
  span.textContent = text;
  standInFor.set(span, el);
  const key = pseudo === '::before' ? 'before' : 'after';
  const marks = (el.getAttribute(MATERIALIZED) ?? '').split(' ').filter(Boolean);
  el.setAttribute(MATERIALIZED, [...marks, key].join(' '));
  if (key === 'before') el.prepend(span);
  else el.append(span);
  return () => {
    span.remove();
    const rest = (el.getAttribute(MATERIALIZED) ?? '').split(' ').filter(m => m && m !== key);
    if (rest.length) el.setAttribute(MATERIALIZED, rest.join(' '));
    else el.removeAttribute(MATERIALIZED);
  };
}

export function extractCase(root) {
  if (!root) throw new Error('no such case');
  const rr = root.getBoundingClientRect();
  const origin = {x: rr.left, y: rr.top};
  const out = {size: [round(rr.width), round(rr.height)], boxes: [], shadows: [], ink: [], decorations: [], masks: [], hidden: [], runs: [], warnings: []};
  let runs = 0;
  // Top-layer elements met during the walk, painted after it.
  const layers = [];
  // Opaque boxes, each with how many inks the walk had met before it: the
  // ones it paints over.
  const opaque = [];

  // Hidden text (`visibility: hidden`) paints nothing but still takes its
  // room, and GPUI rounds its width like any text element's. A copy that
  // only reserves width (ToggleButton's semibold label under the visible
  // one) is a zero-height block, so its room spans the rows of the nearest
  // box around it that has height.
  function hiddenRun(node) {
    const range = document.createRange();
    range.selectNodeContents(node);
    const lines = [...range.getClientRects()];
    const width = Math.max(0, ...lines.map(r => r.width));
    if (!(width > 0)) return;
    let holder = node.parentElement;
    while (holder && holder.getBoundingClientRect().height <= 0) holder = holder.parentElement;
    if (!holder) return;
    const h = holder.getBoundingClientRect();
    const left = Math.min(...lines.map(r => r.left));
    const right = Math.max(...lines.map(r => r.right));
    out.runs.push({run: runs++, width: Math.round(width * 10000) / 10000, rect: rectOf({left, top: h.top, width: right - left, height: h.height}, origin)});
  }

  // Where `text-overflow: ellipsis` cuts the line `node` is on, and the text
  // node the ellipsis follows. The line's text may be spread over inline
  // elements (a list's names, each in a `<bdi>`), and the cut may fall
  // between two of them.
  function ellipsisCut(node) {
    let holder = node.parentElement;
    while (holder && getComputedStyle(holder).display === 'inline') holder = holder.parentElement;
    if (!holder) return null;
    const cs = getComputedStyle(holder);
    if (cs.textOverflow !== 'ellipsis' || cs.overflowX === 'visible') return null;
    const walker = document.createTreeWalker(holder, NodeFilter.SHOW_TEXT);
    const range = document.createRange();
    const texts = [];
    while (walker.nextNode()) {
      range.selectNodeContents(walker.currentNode);
      const rects = [...range.getClientRects()].filter(r => r.width > 0);
      if (rects.length) texts.push({node: walker.currentNode, rects});
    }
    const top = texts[0]?.rects[0].top;
    if (!texts.every(({rects}) => rects.every(r => Math.abs(r.top - top) < 0.01))) return null;
    for (const {node: last, rects} of texts) {
      const end = Math.min(...rects.map(r => r.right));
      if (Math.max(...rects.map(r => r.right)) > end + 0.01) return {end, last};
    }
    if (texts.length < 2) return null;
    const box = holder.getBoundingClientRect();
    const edge = box.right - px(cs.borderRightWidth) - px(cs.paddingRight);
    if (texts.at(-1).rects[0].right <= edge + 0.01) return null;
    textCtx.font = `${cs.fontStyle} ${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`;
    const room = edge - textCtx.measureText('\u2026').width;
    const last = texts.filter(({rects}) => rects[0].right <= room + 0.01).at(-1);
    return last ? {end: last.rects[0].right, last: last.node} : null;
  }

  function visitText(node, cs, opacity, clip) {
    const text = node.data;
    const fill = cs.webkitTextFillColor && cs.webkitTextFillColor !== cs.color ? cs.webkitTextFillColor : cs.color;
    const c = color(fill, opacity);
    // Ink is measured at the screen's device scale, so its bounds are the
    // whole device pixels the glyph covers there, hinting included, as GPUI's
    // glyph sprites are. The baseline uses layout's own rounded ascent.
    const scale = window.devicePixelRatio || 1;
    const font = size => `${cs.fontStyle} ${cs.fontWeight} ${size}px ${cs.fontFamily}`;
    const fontSize = px(cs.fontSize);
    const range = document.createRange();
    const run = runs++;
    // The run's unrounded advance width (its widest line): GPUI rounds each
    // text element's width up to a whole pixel, and the comparator predicts
    // how far that moves what follows.
    range.selectNodeContents(node);
    const lines = [...range.getClientRects()];
    const width = Math.max(0, ...lines.map(r => r.width));
    // Text that paints nothing (a loading Button's label, `color:
    // transparent`) still takes its room, so its run carries where it is
    // laid out instead of the glyphs' ink.
    if (!c) {
      if (width > 0 && lines.length) {
        const left = Math.min(...lines.map(r => r.left));
        const top = Math.min(...lines.map(r => r.top));
        const right = Math.max(...lines.map(r => r.right));
        const bottom = Math.max(...lines.map(r => r.bottom));
        out.runs.push({run, width: Math.round(width * 10000) / 10000, rect: rectOf({left, top, width: right - left, height: bottom - top}, origin)});
      }
      return;
    }
    if (width > 0) out.runs.push({run, width: Math.round(width * 10000) / 10000});
    // run.mjs asks Chrome which font drew each run's element. A stand-in span
    // is gone by then, and Chrome reports a pseudo-element's font for the
    // element it belongs to.
    const owner = standInFor.get(node.parentElement) ?? node.parentElement;
    if (owner) owner.dataset.parityRuns = `${owner.dataset.parityRuns ?? ''} ${run}`.trim();
    // `text-overflow: ellipsis` cutting one line: Chrome reports the whole
    // run and, on the same line, the part it paints, which ends where the
    // ellipsis starts. The characters past it are not painted.
    const cutLine = ellipsisCut(node);
    const limit = cutLine?.end ?? Infinity;
    // `-webkit-line-clamp` ends the last line it shows with an ellipsis
    // when lines follow it. A line cut short reports both the whole line
    // and the part painted before the ellipsis; a line that ends on a whole
    // word gets the ellipsis after its last glyph.
    let clampLine = null;
    if (limit === Infinity && cs.webkitLineClamp && cs.webkitLineClamp !== 'none' && owner) {
      const bottom = owner.getBoundingClientRect().bottom;
      const shown = lines.filter(r => r.bottom <= bottom + 0.5);
      const last = shown.length ? Math.max(...shown.map(r => r.top)) : null;
      if (last != null && lines.some(r => r.top > last + 0.01)) {
        const same = shown.filter(r => Math.abs(r.top - last) < 0.01);
        const end = Math.min(...same.map(r => r.right));
        const cut = same.length > 1 && Math.max(...same.map(r => r.right)) > end + 0.01;
        clampLine = {top: last, end: cut ? end : null};
      }
    }
    let i = 0;
    for (const ch of text) {
      const at = i;
      i += ch.length;
      if (/\s/.test(ch)) continue;
      range.setStart(node, at);
      range.setEnd(node, at + ch.length);
      const r = [...range.getClientRects()].find(r => r.width > 0 || r.height > 0);
      if (r && r.right > limit + 0.01) break;
      if (r && clampLine && Math.abs(r.top - clampLine.top) < 0.01) {
        if (clampLine.end != null && r.right > clampLine.end + 0.01) continue;
        clampLine.after = r.right;
      }
      pushGlyph(ch, r);
    }
    if (cutLine?.last === node) pushGlyph('\u2026', {left: limit, top: lines[0].top}, true);
    if (clampLine) pushGlyph('\u2026', {left: clampLine.end ?? clampLine.after, top: clampLine.top}, true);
    function pushGlyph(ch, r, ellipsis = false) {
      if (!r) return;
      const glyph = ellipsis ? ch : transformed(ch, cs.textTransform);
      textCtx.font = font(fontSize);
      const line = textCtx.measureText(glyph);
      const baseline = r.top + line.fontBoundingBoxAscent;
      // Skia draws horizontal text with each glyph's baseline rounded to a
      // whole device pixel (it positions glyphs by subpixels only along x),
      // so a line laid out at a fractional y paints from the nearest row.
      const painted = Math.round(baseline * scale) / scale;
      textCtx.font = font(fontSize * scale);
      const m = textCtx.measureText(glyph);
      const left = r.left - m.actualBoundingBoxLeft / scale;
      const right = r.left + m.actualBoundingBoxRight / scale;
      const top = painted - m.actualBoundingBoxAscent / scale;
      const bottom = painted + m.actualBoundingBoxDescent / scale;
      if (right - left <= 0 || bottom - top <= 0) return;
      // A glyph counts when more than a device pixel of its ink shows inside
      // its clip, as in the GPUI capture; one clipped to a sliver at the
      // edge does not.
      if (!ellipsis && !showsInside({left, top, right, bottom}, clip, 1 / scale)) return;
      const shown = clip == null ? null : intersect({left, top, right, bottom}, clip);
      const cut = shown && (shown.left > left || shown.top > top || shown.right < right || shown.bottom < bottom);
      out.ink.push({
        rect: [round(left - origin.x), round(top - origin.y), round(right - left), round(bottom - top)],
        color: c,
        what: `glyph '${ch}'`,
        // Chrome places a line's baseline from the font's ascent and descent
        // rounded to whole pixels; the comparator needs them to place GPUI's.
        text: {
          size: fontSize,
          lineHeight: cs.lineHeight === 'normal' ? null : px(cs.lineHeight),
          ascent: line.fontBoundingBoxAscent,
          descent: line.fontBoundingBoxDescent,
          baseline: round(baseline - origin.y),
          run,
        },
        ...(opacity < 1 ? {opacity} : {}),
        ...(cut ? {shown: rectOf({left: shown.left, top: shown.top, width: shown.right - shown.left, height: shown.bottom - shown.top}, origin)} : {}),
      });
    }
  }


  // A <textarea>'s text is no rendered DOM text either. A mirror with the
  // same font, width and wrapping, placed at its content box, gives Chrome's
  // glyph positions for it.
  function visitTextArea(el, cs, opacity, clip) {
    const value = el.value;
    if (!value && !el.placeholder) return;
    const tcs = value ? cs : getComputedStyle(el, '::placeholder');
    const r = el.getBoundingClientRect();
    const paddingLeft = r.left + px(cs.borderLeftWidth);
    const paddingTop = r.top + px(cs.borderTopWidth);
    const left = paddingLeft + px(cs.paddingLeft);
    const top = paddingTop + px(cs.paddingTop) - el.scrollTop;
    const mirror = document.createElement('div');
    Object.assign(mirror.style, {
      position: 'fixed',
      left: `${left}px`,
      top: `${top}px`,
      width: `${el.clientWidth - px(cs.paddingLeft) - px(cs.paddingRight)}px`,
      margin: '0',
      padding: '0',
      border: '0',
      whiteSpace: cs.whiteSpace,
      overflowWrap: cs.overflowWrap,
      wordBreak: cs.wordBreak,
      tabSize: cs.tabSize,
      font: cs.font,
      letterSpacing: cs.letterSpacing,
      lineHeight: cs.lineHeight,
      textTransform: cs.textTransform,
      visibility: 'hidden',
    });
    mirror.textContent = value || el.placeholder;
    document.body.appendChild(mirror);
    try {
      const style = {
        color: tcs.color,
        webkitTextFillColor: tcs.webkitTextFillColor,
        fontStyle: cs.fontStyle,
        fontWeight: cs.fontWeight,
        fontFamily: cs.fontFamily,
        fontSize: cs.fontSize,
        lineHeight: cs.lineHeight,
        textTransform: cs.textTransform,
      };
      // The text scrolls inside the padding box, which clips it.
      const box = {
        left: paddingLeft,
        top: paddingTop,
        right: paddingLeft + el.clientWidth,
        bottom: paddingTop + el.clientHeight,
      };
      visitText(mirror.firstChild, style, opacity, intersect(box, clip));
    } finally {
      mirror.remove();
    }
  }
  // An <input>'s text is no DOM text node. A mirror with the same font and
  // line box, placed where Chrome centers the input's line, gives Chrome's
  // own glyph positions for it.
  function visitInput(el, cs, opacity, clip) {
    const value = el.value;
    if (!value && !el.placeholder) return;
    const tcs = value ? cs : getComputedStyle(el, '::placeholder');
    // `type="password"` draws a disc per character.
    const text = value ? (el.type === 'password' ? '\u2022'.repeat([...value].length) : value) : el.placeholder;
    const r = el.getBoundingClientRect();
    const left = r.left + px(cs.borderLeftWidth) + px(cs.paddingLeft);
    const top = r.top + px(cs.borderTopWidth) + px(cs.paddingTop);
    const height = r.bottom - px(cs.borderBottomWidth) - px(cs.paddingBottom) - top;
    const lineHeight = px(cs.lineHeight);
    const mirror = document.createElement('div');
    Object.assign(mirror.style, {
      position: 'fixed',
      left: `${left}px`,
      top: `${top + (height - lineHeight) / 2}px`,
      margin: '0',
      padding: '0',
      border: '0',
      whiteSpace: 'pre',
      font: cs.font,
      letterSpacing: cs.letterSpacing,
      lineHeight: cs.lineHeight,
      textTransform: cs.textTransform,
      visibility: 'hidden',
    });
    mirror.textContent = text;
    document.body.appendChild(mirror);
    try {
      const style = {
        color: tcs.color,
        webkitTextFillColor: tcs.webkitTextFillColor,
        fontStyle: cs.fontStyle,
        fontWeight: cs.fontWeight,
        fontFamily: cs.fontFamily,
        fontSize: cs.fontSize,
        lineHeight: cs.lineHeight,
        textTransform: cs.textTransform,
      };
      // The input clips its text to its content box.
      const box = {left, top, right: r.right - px(cs.borderRightWidth) - px(cs.paddingRight), bottom: top + height};
      visitText(mirror.firstChild, style, opacity, intersect(box, clip));
    } finally {
      mirror.remove();
    }
  }
  // The radii a box shows: a corner that meets a rounded corner of an
  // ancestor's overflow clip is cut to that curve, as a plate clipped by
  // an Avatar's or a Card's rounded content box. GPUI rounds such a box
  // itself, so it reports the radius it paints with. A corner the box
  // paints nothing at (no fill, no border on either side meeting there)
  // shows no curve, so it keeps its own radius.
  function clipRadii(shown, rad, clip, filled, border) {
    if (!clip?.rounded?.length) return rad;
    const corners = [
      [shown.left, shown.top],
      [shown.right, shown.top],
      [shown.right, shown.bottom],
      [shown.left, shown.bottom],
    ];
    const sides = [[0, 3], [0, 1], [2, 1], [2, 3]];
    return rad.map((own, i) => {
      if (!filled && !sides[i].some(s => border[s] > 0)) return own;
      const [x, y] = corners[i];
      const cut = clip.rounded.find(c => c.corner === i && Math.abs(c.x - x) < 0.5 && Math.abs(c.y - y) < 0.5);
      return cut ? Math.max(own, cut.r) : own;
    });
  }
  // Where a cell of a table with a collapsed border of its own paints, or
  // null for any other element. Chrome centers each line on the edge
  // between two layout boxes, so the end and bottom borders a cell draws are
  // half their width past its box, as is the start of what it encloses. The
  // table's border alone is painted along the table's edges.
  function collapsedCell(el, cs, r, clip) {
    if (cs.display !== 'table-cell' || cs.borderCollapse !== 'collapse') return null;
    const table = el.closest('table');
    if (!table) return null;
    const ts = getComputedStyle(table);
    const width = side => (ts[`border${side}Style`] === 'none' ? 0 : px(ts[`border${side}Width`]));
    if (!['Top', 'Right', 'Bottom', 'Left'].every(side => width(side) > 0)) return null;
    const t = table.getBoundingClientRect();
    const inside = {left: t.left + width('Left'), top: t.top + width('Top'), right: t.right - width('Right'), bottom: t.bottom - width('Bottom')};
    const rect = new DOMRect(r.left + width('Left') / 2, r.top + width('Top') / 2, r.width, r.height);
    return {rect, clip: {...clip, ...intersect(inside, clip)}};
  }
  // A box's background, border, shadows and outline. `r` is its border box
  // on the page.
  function paintBox(cs, r, opacity, clip, what) {
    const flat = flatBackground(cs);
    const background = withOpacity(flat.color, opacity);
    const gradient = flat.gradient && canonicalGradient(flat.gradient, opacity);
    const widths = [cs.borderTopWidth, cs.borderRightWidth, cs.borderBottomWidth, cs.borderLeftWidth].map(px);
    const styles = [cs.borderTopStyle, cs.borderRightStyle, cs.borderBottomStyle, cs.borderLeftStyle];
    const sideColors = [cs.borderTopColor, cs.borderRightColor, cs.borderBottomColor, cs.borderLeftColor].map(v => color(v, opacity));
    const border = widths.map((w, s) => (styles[s] === 'none' || styles[s] === 'hidden' || !sideColors[s] ? 0 : w));
    const borderColors = [...new Set(sideColors.filter((_, s) => border[s] > 0))];
    if (borderColors.length > 1) out.warnings.push(`${what} has different border colors per side: ${borderColors.join(', ')}`);
    const rad = radii(cs, r.width, r.height);
    let own = null;
    // An ancestor's overflow clip cuts a box down to what shows; GPUI
    // reports a clipped quad the same way.
    const shown = intersect({left: r.left, top: r.top, right: r.right, bottom: r.bottom}, clip);
    const seen = visibleBorder(border, r, shown);
    if (background || gradient || seen.some(w => w > 0)) {
      out.boxes.push({
        rect: rectOf({left: shown.left, top: shown.top, width: shown.right - shown.left, height: shown.bottom - shown.top}, origin),
        background,
        ...(gradient ? {gradient} : {}),
        border: seen,
        borderColor: borderColors[0] ?? null,
        radii: clipRadii(shown, rad, clip, Boolean(background || gradient), border),
        what,
        ...(opacity < 1 ? {opacity} : {}),
      });
      own = out.boxes.at(-1);
      if (!gradient && background?.endsWith('FF')) opaque.push({rect: own.rect, over: out.ink.length});
    }
    for (const layer of shadowLayers(cs.boxShadow)) {
      const c = color(layer.colorText === 'currentcolor' ? cs.color : layer.colorText, opacity);
      if (!c) continue;
      // The shape the shadow is cast from: the border box moved by the
      // offset, grown by the spread. An inset shadow fills the padding box,
      // inside the border, around a hole: the padding box shrunk by the
      // spread.
      const grow = layer.inset ? -layer.spread : layer.spread;
      const [bt, br, bb, bl] = layer.inset ? widths : [0, 0, 0, 0];
      const box = {left: r.left + bl, top: r.top + bt, width: r.width - bl - br, height: r.height - bt - bb};
      const boxRadii = layer.inset
        ? [rad[0] - Math.max(bt, bl), rad[1] - Math.max(bt, br), rad[2] - Math.max(bb, br), rad[3] - Math.max(bb, bl)].map(v => Math.max(0, v))
        : rad;
      // A drop shadow paints only outside its box: a fixed box's whose
      // outside lies past the viewport (a fullscreen dialog's) shows nothing.
      if (!layer.inset && cs.position === 'fixed') {
        const shown = intersect(
          {
            left: box.left + layer.x - grow - layer.blur,
            top: box.top + layer.y - grow - layer.blur,
            right: box.left + box.width + layer.x + grow + layer.blur,
            bottom: box.top + box.height + layer.y + grow + layer.blur,
          },
          {left: 0, top: 0, right: innerWidth, bottom: innerHeight},
        );
        const covered =
          shown.left >= r.left && shown.top >= r.top && shown.right <= r.right && shown.bottom <= r.bottom;
        if (covered || shown.right <= shown.left || shown.bottom <= shown.top) continue;
      }
      out.shadows.push({
        cast: [
          round(box.left - origin.x + layer.x - grow),
          round(box.top - origin.y + layer.y - grow),
          round(box.width + 2 * grow),
          round(box.height + 2 * grow),
        ],
        radii: boxRadii.map(v => (v > 0 ? round(Math.max(0, v + grow)) : 0)),
        elementRadii: boxRadii.map(round),
        blur: layer.blur,
        color: c,
        inset: layer.inset,
        what: `${what} ${layer.x}px ${layer.y}px ${layer.blur}px ${layer.spread}px`,
        ...(layer.inset && opacity < 1 ? {opacity} : {}),
      });
    }
    paintOutline(cs, r, opacity, clip, what, own);
    return own;
  }
  // A box's outline; `own` is the box paintBox pushed for it, if any.
  function paintOutline(cs, r, opacity, clip, what, own = null) {
    const rad = radii(cs, r.width, r.height);
    const ow = px(cs.outlineWidth);
    const oc = color(cs.outlineColor, opacity);
    if (cs.outlineStyle !== 'none' && ow > 0 && oc) {
      const off = px(cs.outlineOffset);
      const grow = off + ow;
      // An ancestor's overflow clip cuts the outline too, as it cuts boxes.
      const ring = {left: r.left - grow, top: r.top - grow, right: r.right + grow, bottom: r.bottom + grow};
      const shown = intersect(ring, clip);
      // An outline drawn just inside a borderless box (an offset of minus
      // its width, as a menu row's) paints what a border over the box's
      // background paints, and GPUI draws it as one: one box.
      if (grow === 0 && own && own.border.every(w => w === 0)) {
        own.border = [ow, ow, ow, ow];
        own.borderColor = oc;
        return;
      }
      const seen = visibleBorder([ow, ow, ow, ow], ring, shown);
      if (seen.every(w => w === 0)) return;
      const box = {
        rect: rectOf({left: shown.left, top: shown.top, width: shown.right - shown.left, height: shown.bottom - shown.top}, origin),
        background: null,
        border: seen,
        borderColor: oc,
        radii: clipRadii(shown, rad.map(v => (v > 0 ? round(v + grow) : 0)), clip, false, seen),
        what: `${what} outline`,
      };
      // Likewise over a backdrop of the same shape (an AppShell's rounded
      // content surface): `merge_borders` in crates/parity/src/render.rs
      // reads the two as one box on the GPUI side.
      const same = (a, b) => a.every((v, i) => Math.abs(v - b[i]) < 0.01);
      const backdrop =
        grow === 0 && out.boxes.findLast(b => b.border.every(w => w === 0) && same(b.rect, box.rect) && same(b.radii, box.radii));
      if (backdrop) {
        backdrop.border = seen;
        backdrop.borderColor = oc;
        return;
      }
      out.boxes.push(box);
    }
  }
  // Where an absolutely positioned pseudo-element of `el` paints, when `el`
  // is its containing block; null when that cannot be read off the styles.
  function pseudoRect(el, cs, r, ps) {
    if (ps.position !== 'absolute' || cs.position === 'static') return null;
    const flat = t => t === 'none' || t === 'matrix(1, 0, 0, 1, 0, 0)';
    if (!flat(cs.transform)) return null;
    // A translation alone moves the box (a pinned Table column's shadow
    // strip, pushed past the column's edge by its own width).
    const shift = /^matrix\(1, 0, 0, 1, (-?[\d.e-]+), (-?[\d.e-]+)\)$/.exec(ps.transform);
    // A scale along the axes shrinks the box toward its transform origin (a
    // Stepper connector's fill, scaled from 0 to 1 along its track).
    const scaled = shift ? null : /^matrix\((-?[\d.e-]+), 0, 0, (-?[\d.e-]+), (-?[\d.e-]+), (-?[\d.e-]+)\)$/.exec(ps.transform);
    if (ps.transform !== 'none' && !shift && !scaled) return null;
    const sides = [ps.left, ps.top, ps.width, ps.height];
    if (sides.some(v => !v.endsWith('px'))) return null;
    // The `translate` property moves the box as a transform would (a
    // reorderable List's insertion line).
    const moved = !ps.translate || ps.translate === 'none' ? [] : ps.translate.split(/\s+/);
    if (moved.some(v => !v.endsWith('px'))) return null;
    const [dx, dy] = [px(moved[0] ?? '0px') + (shift ? +shift[1] : 0), px(moved[1] ?? '0px') + (shift ? +shift[2] : 0)];
    const content = ps.boxSizing === 'border-box';
    const extra = (a, b) => (content ? 0 : px(ps[`padding${a}`]) + px(ps[`padding${b}`]) + px(ps[`border${a}Width`]) + px(ps[`border${b}Width`]));
    // A cell of a table with collapsed borders lays out with its share of
    // the borders it shares, which its computed widths do not give (nor
    // clientLeft, which rounds): a probe filling its padding box measures it.
    let pad = {left: r.left + px(cs.borderLeftWidth), top: r.top + px(cs.borderTopWidth)};
    if (cs.display === 'table-cell' && cs.borderCollapse === 'collapse') {
      const probe = document.createElement('span');
      probe.style.cssText = 'position:absolute;inset:0;margin:0;border:0;padding:0;display:block;transform:none;translate:none';
      el.appendChild(probe);
      pad = probe.getBoundingClientRect();
      probe.remove();
    }
    let left = pad.left + px(ps.left) + dx;
    let top = pad.top + px(ps.top) + dy;
    let width = px(ps.width) + extra('Left', 'Right');
    let height = px(ps.height) + extra('Top', 'Bottom');
    if (scaled) {
      const [sx, sy, tx, ty] = scaled.slice(1).map(Number);
      const [ox, oy] = ps.transformOrigin.split(/\s+/).map(px);
      left += ox * (1 - sx) + tx;
      top += oy * (1 - sy) + ty;
      width *= sx;
      height *= sy;
    }
    return {left, top, width, height, right: left + width, bottom: top + height};
  }
  // An empty-content pseudo-element's box, in paint order: `::before` under
  // the element's children, `::after` over them.
  function visitPseudo(el, cs, r, pseudo, opacity, clip, what, own = null) {
    const ps = getComputedStyle(el, pseudo);
    if (ps.content === 'none' || ps.content === 'normal' || ps.display === 'none') return;
    const paints =
      color(ps.backgroundColor, opacity) ||
      (ps.backgroundImage && ps.backgroundImage !== 'none') ||
      (ps.boxShadow && ps.boxShadow !== 'none') ||
      ([ps.borderTopWidth, ps.borderRightWidth, ps.borderBottomWidth, ps.borderLeftWidth].some(w => px(w) > 0) && ps.borderTopStyle !== 'none') ||
      (ps.content !== '""' && ps.content !== "''");
    if (!paints) return;
    const po = opacity * (parseFloat(ps.opacity) || 0);
    if (po <= 0 || ps.visibility !== 'visible') return;
    const pr = pseudoRect(el, cs, r, ps);
    if (!pr || (ps.content !== '""' && ps.content !== "''")) {
      out.warnings.push(`${what}${pseudo} paints (content ${ps.content}) but its box cannot be measured`);
      return;
    }
    // A layer that lays an opaque fill over the element's bottom border
    // hides it (a pinned Table cell's `::before`, which redraws the divider
    // over its base): the element's border there does not show.
    const covers =
      own &&
      own.border[2] > 0 &&
      px(ps.borderBottomWidth) > 0 &&
      po >= 1 &&
      pr.left <= r.left + 1 &&
      pr.right >= r.right - 1 &&
      pr.bottom >= r.bottom - 0.01 &&
      splitTopLevel(ps.backgroundImage).some((layer, i) => {
        const m = /^linear-gradient\((.*)\)$/s.exec(layer);
        if (!m || !underBottomBorder(ps, i)) return false;
        const colors = splitTopLevel(m[1]).filter(a => !/^(to\s|[-\d.]+(deg|turn|rad))/.test(a));
        return colors.length > 0 && colors.every(c => rgba(c)[3] >= 1);
      });
    if (covers) {
      // With no fill of its own (a row at rest), the layer only redraws the
      // element's divider over the element's own base: one box with that
      // border, as GPUI paints it.
      const fill = flatBackground(ps);
      const sides = [ps.borderTopWidth, ps.borderRightWidth, ps.borderLeftWidth].every(w => px(w) === 0);
      if (sides && !fill.gradient && !withOpacity(fill.color, po)) return;
      own.border = [own.border[0], own.border[1], 0, own.border[3]];
      if (own.border.every(w => w === 0)) own.borderColor = null;
    }
    if (pr.width > 0 && pr.height > 0) paintBox(ps, pr, po, clip, `${what}${pseudo}`);
  }
  function visit(el, parentOpacity, clip, layer = false) {
    if (!layer && inTopLayer(el)) {
      layers.push(el);
      return;
    }
    const cs = getComputedStyle(el);
    if (cs.display === 'none') return;
    if (fullyClipped(cs)) return;
    const opacity = parentOpacity * (parseFloat(cs.opacity) || 0);
    if (opacity <= 0) return;
    const r = el.getBoundingClientRect();
    const visible = cs.visibility === 'visible' && intersects(r, clip);
    const what = describe(el);

    if (el instanceof SVGSVGElement) {
      if (visible && r.width > 0 && r.height > 0) {
        for (const ink of svgInks(el, r, cs, opacity)) {
          out.ink.push({
            rect: rectOf(ink.rect, origin),
            color: ink.color ?? '#00000000',
            what: `${what} icon`,
            ...(opacity < 1 ? {opacity} : {}),
          });
        }
      }
      return;
    }

    const boxed = visible && r.width > 0 && r.height > 0;
    // A pseudo-element with text becomes a child the walk reads like any
    // other until the element is done.
    let before = null;
    // Chrome outlines a box without area too (a ResizeHandle without its
    // divider line), though it paints nothing else for it.
    if (visible && !boxed && (r.width > 0 || r.height > 0)) paintOutline(cs, r, opacity, clip, what);
    if (boxed) {
      // A mask fades what the element paints; the screenshots compare it.
      if (cs.maskImage && cs.maskImage !== 'none') {
        const shown = intersect({left: r.left, top: r.top, right: r.right, bottom: r.bottom}, clip);
        out.masks.push({
          rect: rectOf({left: shown.left, top: shown.top, width: shown.right - shown.left, height: shown.bottom - shown.top}, origin),
          image: cs.maskImage,
          what,
        });
        for (const band of transparentBands(cs.maskImage, r)) {
          const part = intersect(band, clip);
          if (part.right > part.left && part.bottom > part.top) {
            out.hidden.push(rectOf({left: part.left, top: part.top, width: part.right - part.left, height: part.bottom - part.top}, origin));
          }
        }
      }
      const parts = cs.display === 'inline' ? [...el.getClientRects()].filter(p => p.width > 0 && p.height > 0) : [];
      let own = null;
      if (parts.length > 1) {
        parts.forEach((part, i) => paintBox(sliced(cs, i === 0, i === parts.length - 1), part, opacity, clip, what));
      } else {
        const cell = collapsedCell(el, cs, r, clip);
        own = paintBox(cs, cell?.rect ?? r, opacity, cell?.clip ?? clip, what);
      }
      // GPUI's side records an image as white ink over its box; the
      // screenshots compare what it shows.
      if (el instanceof HTMLImageElement && el.naturalWidth > 0) {
        const shown = intersect({left: r.left, top: r.top, right: r.right, bottom: r.bottom}, clip);
        out.ink.push({
          rect: rectOf({left: shown.left, top: shown.top, width: shown.right - shown.left, height: shown.bottom - shown.top}, origin),
          color: '#FFFFFFFF',
          what: `${what} image`,
        });
      }
      // Chrome draws a decoration inside its element, under the text in it.
      const lines = cs.textDecorationLine;
      const decorationColor = color(cs.textDecorationColor, opacity);
      if (lines && lines !== 'none' && decorationColor && el.textContent.trim()) {
        out.decorations.push({rect: rectOf(decorationRect(el, r), origin), color: decorationColor, what: `${what} ${cs.textDecorationStyle} ${lines}`});
      }
      before = materializePseudo(el, '::before');
      if (!before) visitPseudo(el, cs, r, '::before', opacity, clip, what, own);
    }

    if (el instanceof HTMLInputElement && visible) visitInput(el, cs, opacity, clip);
    if (el instanceof HTMLTextAreaElement) {
      // Its DOM children are only its initial value, never painted.
      if (visible) visitTextArea(el, cs, opacity, clip);
      return;
    }

    // Each axis clips on its own: `overflow-x: clip` leaves `overflow-y`
    // visible (any other value turns the visible axis to `auto`).
    let childClip = clip;
    const clipX = cs.overflowX !== 'visible';
    const clipY = cs.overflowY !== 'visible';
    if (clipX || clipY) {
      // Overflow clips to the padding box, inside the border.
      const [bt, brw, bb, bl] = [cs.borderTopWidth, cs.borderRightWidth, cs.borderBottomWidth, cs.borderLeftWidth].map(px);
      const own = {
        left: clipX ? r.left + bl : -Infinity,
        top: clipY ? r.top + bt : -Infinity,
        right: clipX ? r.right - brw : Infinity,
        bottom: clipY ? r.bottom - bb : Infinity,
      };
      childClip = intersect(own, clip);
      // Both axes clip rounded by the inner radii.
      const outer = radii(cs, r.width, r.height);
      if (clipX && clipY && outer.some(v => v > 0)) {
        const inner = [
          outer[0] - Math.max(bt, bl),
          outer[1] - Math.max(bt, brw),
          outer[2] - Math.max(bb, brw),
          outer[3] - Math.max(bb, bl),
        ];
        const pad = {left: r.left + bl, top: r.top + bt, right: r.right - brw, bottom: r.bottom - bb};
        const at = [
          [pad.left, pad.top],
          [pad.right, pad.top],
          [pad.right, pad.bottom],
          [pad.left, pad.bottom],
        ];
        childClip.rounded = [
          ...(clip?.rounded ?? []),
          ...inner.flatMap((v, corner) => (v > 0 ? [{corner, x: at[corner][0], y: at[corner][1], r: round(v)}] : [])),
        ];
      } else if (clip?.rounded) {
        childClip.rounded = clip.rounded;
      }
    }
    const after = boxed ? materializePseudo(el, '::after') : null;
    for (const child of el.childNodes) {
      if (child.nodeType === Node.TEXT_NODE) {
        if (visible || cs.visibility === 'visible') visitText(child, cs, opacity, childClip);
        else if (cs.visibility === 'hidden') hiddenRun(child);
      } else if (child.nodeType === Node.ELEMENT_NODE) {
        visit(child, opacity, childClip);
      }
    }
    if (after) after();
    // The element's own overflow clips its `::after`, as it clips its children.
    else if (boxed) visitPseudo(el, cs, r, '::after', opacity, childClip, what);
    if (before) before();
  }

  let opacity = 1;
  for (let a = root.parentElement; a; a = a.parentElement) opacity *= parseFloat(getComputedStyle(a).opacity) || 0;
  for (const child of root.children) visit(child, opacity, null);
  // In the order they opened, which for one case is document order; a layer
  // opened inside another joins the list while its opener is visited.
  for (let n = 0; n < layers.length; n++) visit(layers[n], 1, null, true);
  // A glyph an opaque box paints over, such as text scrolled under a
  // TabList's arrow, shows little or nothing of itself in the screenshot.
  for (const {rect, over} of opaque) {
    const [x, y, w, h] = rect;
    let covers = false;
    for (const ink of out.ink.slice(0, over)) {
      const [ix, iy, iw, ih] = ink.rect;
      if (ink.text && ix < x + w && ix + iw > x && iy < y + h && iy + ih > y) covers = ink.covered = true;
    }
    if (covers) out.hidden.push(rect);
  }
  return out;
}
