/**
 * What Astryx's Markdown parser makes of a range of sources, for the test
 * that compares the Rust port with it.
 *
 * Each sample is `[source, flags, tree]`. The flags say what it is read with:
 * `c` cites the sources `src` and `1`, `a` links bare addresses, `m` reads
 * math, `s` is a source still being written. In a tree, text is a string and
 * every other node an array of its name, what it holds and its children.
 */

import fs from 'node:fs';

import {
  createIncrementalState,
  parseMarkdown,
  parseMarkdownIncremental,
  trimStreamingArtifacts,
} from '@astryxdesign/core/Markdown/utils';

const SOURCES = new Set(['src', '1']);

/** Sources that each hold one thing to get right. */
const documents = [
  // Blocks.
  '# One\n## Two ##\n###### Six\n####### Seven\n#None\n#\n   ### Indented\n    # Four',
  'Setext\n===\nand\n---\ntext', 'a\n***\n- - -\n__ _\n--\n-_-',
  '```js title=x\ncode\n  more\n```\nafter', '~~~\n```\n~~~~', '  ```\n   a\n  b\n c\n  ```',
  '```\nopen\n\n', '> ```\n> open\n> \n\ntext', '``` c++\nx\n   ```  \n```js',
  '![alt *text*](a.png)\ntext', '![alt](a.png) tail', '![a](javascript:x)', '![](<a b.png> "title")  ',
  '| a | b |\n|---|:-:|\n| 1 | 2 |\n| 3 |\n| 4 | 5 | 6 |\nend', 'a | b\n-: | :-\n`x\\|y` | **z\\|w**\n\nend',
  'text\n| a |\n|---|\n', '| a |\n| b |', '|a|\r\n|-|\r\n|b|\r\n',
  // Quotes.
  '> one\n> two\nlazy\n\n> new', '>a\n>\tb\n> > deep\nlazy', '> # H\nnot lazy', '> - a\nlazy\n- b', '>\n> a\n>\nb', '> | a |\n> |---|\n| b |',
  // Lists.
  '- a\n- b\n\n- c\n\n\n- d', '- a\n  - b\n    - c\n      - d\n- e', '- a\n* b\n+ c\n1. d\n2) e\n7) f',
  '3. three\n4. four\n   more\n\n   para\n\nout', '- a\n\n  b\n\n c', '-     code\n- \n-\n- x', '- a\nlazy\n  > q\nlazy\n- ```\n  x\n  ```\nout',
  '- [ ] todo\n- [x] done\n- [X] up\n- [] no\n- [ ]no\n  - [x] sub', '1. a\n\n   - b\n\n     c\n2. d', 'text\n- a\n\ntext\n2. b\n\ntext\n1. c', '- a\n- * * *\n- b\n* * *', '0. a\n1. b\n12345678901. c',
  '          - ten\n         - nine\n', '- a\n   - b\n  - c\n - d',
  // Emphasis.
  '*a* _b_ **c** __d__ ***e*** ___f___', '**a *b* c** *a **b** c*', 'a*b*c a_b_c *a*b _a_b', '*a **b* c**', '**a* *b**', '***a** b* ***c* d**', '* a * _ b _', '*(a)*b **"q"**x', '****a**** *****b*****', '*a\nb* _c  \nd_',
  '~~a~~ ~b~ ~~~c~~~ ~~a **b~~ c**', 'foo***bar***baz*** *a*** **a***', '*a `*` b* **a [b*](u)**', 'é*é*é «*a*» 。*a*。', '\\*a* *b\\* \\\\*c*',
  // Code and breaks.
  '`a` ``b ` c`` ` d ` `` ` `` `e', '`a\nb` `\\`', 'a  \nb\\\nc \nd\\', 'a  \r\nb\\\r\nc\r\nd', 'a   ',
  // Links.
  '[a](b) [a](<b c> "t") [a](b \'t\') [a]( b (t) ) [a](b c) [a]()', '[a [b](c)](d) [![i](j)](k) [a [b] c](d)', '[a](b(c)d) [a](b\\)c) [a](b(c) [a](<b)c>)', '[`a]b`](c) [a\\]b](c) [a](\nb\n)', '[a](javascript:x) [b](JAVA\tSCRIPT:x) [c](data:text/plain,x) [d](&#106;avascript:x) [e](mailto:a@b.c)', '[a](<b) [a](<b>c) [a](<b\nc>) [a](<b> "t" x)', '[*a*](b "x\\"y") [a] (b) [a]: b',
  '[one][ref] [ref][] [Ref] [ref][nope] [nope][ref] [ nope ]\n\n[ref]: /url "title"\n[ref]: /second\n', '[a]: <>\n[b]: /u\n"title"\n[c]: /u "t" x\n[^d]: /u\n[e]:\n/u\n\n[a] [b] [c] [^d] [e]', 'para\n[a]: /u\n\n[a]\n\n> [b]: /v\n> [b]\n\n[b]', '# h\n[a]: javascript:x\n[a]: /ok\n\n[a] ![a]', '[Foo  Bar]: /u\n\n[foo\nbar] ![foo bar][] ![alt][foo bar]',
  '![a *b* `c` ![d](e)](f) ![a\\\nb](c)', '!\\[a](b) \\[a](b) [a\\](b)',
  // References.
  '&amp; &copy; &#35; &#x41; &nope; &copy \\&amp; &NotEqualTilde; `&amp;`', '[a&amp;b](c&amp;d "&quot;") &#0; &lt;b&gt;', '<b>html</b> <!-- x -->\n<div>\nx\n</div>',
  // Citations.
  ['A [src] b【1】 [src](u) [nope] 【nope】 [1][src] ![src] [`src`]\n\n[src]: /u', 'c'], ['[src]: /u\n\n[src] 【src', 'c'],
  // Math.
  ['$a$ $ b$ $b $ $20 and $30 $x$1 1$x$ \\$a$ $a\\$b$ $$a$$ $a\nb$', 'm'], ['$$\nx = 1\n$$\n$$y$$\ntext\n$$\nz\n$$\n\n$$ open', 'm'], ['- $$\n  a\n  $$\n> $$\n> b\n> $$\n\n$$\n\n$$', 'm'], ['`$a$` *$b*c$* $a$', 'm'],
  // Bare addresses.
  ['See https://a.com/b_c. (http://a.com/(x)) www.a.com, a@b.co mailto:x@y.zz a@b', 'a'], ['<https://a.com?x=1> <a@b.co> <javascript:x> xhttps://a.com =www.a.com [https://a.com](b) `www.a.com`', 'a'], ['**https://a.com** ~~www.b.com~~ https://a.com\\_b https://a.com&amp;x a.b@c.d@e.f', 'a'],
  // Sources still being written.
  ...[
    'text **bo', 'text **', 'text *it ', 'a [link](http', 'a [link]', '![al', 'a `co', 'a `', 'a ~~st', 'a ~', 'a ~~st~~', '# Head **x', '- a\n- ', '1. a\n2. ', '| a | b |', '| a | b |\n|--', '| a | b |\n|---|---|\n| 1', 'a \\| b', '```js\n- a\n| x\n\n', 'para\n\n- \n', '-', 'a\n\n\n', '**a *b', '***a', '- a\n\n  b **c', '[a]\n\n[a]: /u', 'a\r\n\r\nb\r\n',
  ].map(source => [source, 's']),
  ...['a $x', 'a $x$ $', 'cost $5 and $6 $', 'a\n\n$$\nx', '- $$\n  a', '- $$\n  a\n  $$ ', '> $$\n> x\ntext', '$$\nx\n$$'].map(source => [source, 'ms']),
];

/** What the generated sources are put together from. */
const fragments = [
  'a', 'word', ' ', ' ', '  ', '\n', '\n', '\n\n', '  \n', '\\\n', '\t', '\r\n', '*', '*', '**', '***', '_', '__', '~~', '~',
  '`', '``', '[', ']', '(', ')', '](', '](u)', '[a](b)', '![', '![i](s)', '<', '>', '"', "'", ':', '\n[a]: /u', '\n[b]: <x y> "t"\n', '[a]', '[b][]', '[a][b]',
  '# ', '\n## ', '#', '\n> ', '\n>', '> ', '- ', '\n- ', '\n  - ', '\n* ', '\n1. ', '\n2. ', '\n3) ', '\n    ', '\n  ', '\n   ', '[ ] ', '[x] ', '\n---\n', '\n***\n', '\n```\n', '\n~~~js\n', '\n```x y\n', '    ',
  '|', '| a | b |', '\n|---|---|\n', '\n|:-:|\n', '\\|', '\\', '\\*', '&amp;', '&', ';', '&#65;', '!', '.', ',', '«', 'é', '日本', '【src】', '[src]', '【', '】', '[1]', '$', '$$', '\n$$\n', '$x$', '1',
  'https://a.com', 'www.a.com', 'a@b.co', '<https://a.com>', '/', '=', 'javascript:x',
];
const flagSets = ['', '', '', 'c', 'a', 'm', 's', 'cam', 'ms', 'cs'];

/** `count` sources of random fragments, the same on every run. */
export function* generated(count, seed = 1) {
  let state = seed;
  const below = n => {
    // The minimal standard generator (Park and Miller), exact in doubles.
    state = (state * 48271) % 2147483647;
    return state % n;
  };
  for (let i = 0; i < count; i++) {
    const length = 2 + below(16);
    const source = Array.from({length}, () => fragments[below(fragments.length)]).join('');
    yield [source, flagSets[below(flagSets.length)]];
  }
}

/** Runs of text as one node: how Astryx splits text does not show. */
function joined(nodes) {
  const out = [];
  for (const node of nodes) {
    if (typeof node === 'string' && typeof out.at(-1) === 'string') out.push(out.pop() + node);
    else out.push(node);
  }
  return out;
}

const inlines = nodes => joined(nodes.map(inline));

function inline(node) {
  switch (node.type) {
    case 'text': return node.content;
    case 'code': return ['code', node.content];
    case 'math': return ['math', node.value];
    case 'bold': return ['strong', ...inlines(node.children)];
    case 'italic': return ['emphasis', ...inlines(node.children)];
    case 'strikethrough': return ['delete', ...inlines(node.children)];
    case 'link': return ['link', node.href, ...inlines(node.children)];
    case 'image': return ['image', node.src, node.alt];
    case 'citation': return ['citation', node.sourceId];
    case 'break': return ['break'];
    default: throw new Error(`Markdown samples: unknown inline node ${node.type}`);
  }
}

function block(node) {
  switch (node.type) {
    case 'paragraph': return ['paragraph', ...inlines(node.children)];
    case 'heading': return ['heading', node.level, ...inlines(node.children)];
    case 'codeblock': return ['codeblock', node.language, node.content];
    case 'math': return ['math', node.value];
    case 'blockquote': return ['quote', ...node.children.map(block)];
    case 'list': return ['list', node.start ?? null, ...node.items.map(item => [item.checked ?? null, ...item.children.map(block)])];
    case 'table': return ['table', node.alignments, ...[node.headers, ...node.rows].map(row => row.map(cell => inlines(cell.children)))];
    case 'hr': return ['rule'];
    case 'image': return ['image', node.src, node.alt];
    default: throw new Error(`Markdown samples: unknown block ${node.type}`);
  }
}

export function sample([source, flags]) {
  const options = {
    sourceIds: flags.includes('c') ? SOURCES : undefined,
    autolink: flags.includes('a') ? 'gfm' : undefined,
    ...(flags.includes('m') ? {math: true} : {}),
  };
  const nodes = flags.includes('s')
    ? parseMarkdownIncremental(trimStreamingArtifacts(source, options), createIncrementalState(), options)
    : parseMarkdown(source, options);
  return [source, flags, nodes.map(block)];
}

export function markdownSamples() {
  const written = documents.map(document => (typeof document === 'string' ? [document, ''] : document));
  return [...written, ...generated(400)].map(sample);
}

/**
 * The HTML named character references, one `name=hex[,hex]` a line, from the
 * table Astryx's `characterReferences.ts` inlines and does not export.
 */
export function characterReferences(core) {
  const source = fs.readFileSync(`${core}/src/Markdown/characterReferences.ts`, 'utf8');
  const table = source.match(/const NAMED_REFERENCES =\s*'([^']+)'/)?.[1].split(' ');
  if (!table?.every(entry => /^\w+=[\da-f]+(,[\da-f]+)*$/.test(entry))) {
    throw new Error('characterReferences.ts: NAMED_REFERENCES has another shape');
  }
  return table;
}

// `node markdown.mjs <count> [seed]` prints samples of that many generated
// sources, to compare the parsers on more than the ones kept:
// `MARKDOWN_SAMPLES=<file> cargo test -p gpui-asterism --lib trees_match`.
if (process.argv[1] === import.meta.filename) {
  const [count, seed] = process.argv.slice(2).map(Number);
  process.stdout.write(JSON.stringify([...generated(count, seed)].map(sample)));
}
