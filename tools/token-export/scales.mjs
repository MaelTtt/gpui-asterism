/**
 * What Astryx makes of a range of derived themes, for the test that compares
 * Rust's runtime themes (`asterism_tokens::custom`) with them.
 *
 * Each sample extends a published theme through core's `defineTheme` and
 * keeps the tokens and component rule values that differ from it.
 */

const accents = [
  '#0064E0', '#7C3AED', '#B7410E', '#00A86B', '#FFD400', '#FF0000', '#00FF00', '#0000FF',
  '#000000', '#FFFFFF', '#808080', '#48CAE4', '#E11D48', '#1D1C11', '#F9A8D4',
];
const neutralStyles = ['warm', 'cool', 'neutral'];

/** The inputs: Rust's test reads the same fields. */
const inputs = [
  // The color scale: every seed on one theme, styles and contrasts by turns.
  ...accents.map((accent, i) => ({
    base: 'neutral',
    color: {
      accent,
      neutralStyle: neutralStyles[i % 3],
      contrast: i % 2 ? 'high' : 'standard',
    },
  })),
  {base: 'astryx', color: {accent: ['#0064E0', '#48CAE4']}},
  {base: 'stone', color: {neutralStyle: 'warm'}},
  {base: 'butter', color: {contrast: 'high'}},
  // The other scales.
  ...[[4, 0], [4, 0.5], [4, 1], [4, 1.5], [5, 1.3], [3, 2]].map(([base, multiplier]) => ({
    base: 'neutral',
    radius: {base, multiplier},
  })),
  ...[[12, 1.125], [13, 1.15], [14, 1.2], [15, 1.333], [16, 1.25], [18, 1.5]].map(([base, ratio]) => ({
    base: 'gothic',
    typography: {scale: {base, ratio}},
  })),
  {base: 'neutral', motion: {fast: 100, medium: 250, ratio: 0.75}},
  {base: 'astryx', motion: {fast: 200, medium: 500, slow: 1200, ratio: 0.7}},
  {base: 'chocolate', typography: {body: {family: 'Inter', fallbacks: 'sans-serif'}}},
  {base: 'chocolate', typography: {heading: {family: 'Lora'}, code: {family: 'Fira Code', fallbacks: 'monospace'}}},
  // Single tokens, which beat the scales and carry what follows them.
  {base: 'neutral', color: {accent: '#7C3AED'}, tokens: {'--color-accent': ['#112233', '#AABBCC']}},
  {base: 'matcha', tokens: {'--color-accent': '#7C3AED', '--color-on-dark': '#FFEEDD', '--radius-container': '20px'}},
  // Mid-tone surfaces, on which status text ends up white or black.
  {base: 'astryx', tokens: {'--color-background-surface': ['#AC58C0', '#EC7A00'], '--color-error': '#D6E720', '--color-on-dark': '#AA4500'}},
  // Everything at once, on every theme.
  ...['astryx', 'butter', 'chocolate', 'gothic', 'matcha', 'neutral', 'stone', 'y2k'].map((base, i) => ({
    base,
    color: {accent: accents[i], neutralStyle: neutralStyles[i % 3]},
    radius: {base: 4, multiplier: 1.5},
    typography: {scale: {base: 15, ratio: 1.2}, body: {family: 'Inter', fallbacks: 'sans-serif'}},
    motion: {fast: 150, medium: 350, slow: 800, ratio: 0.8},
  })),
];

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/** Every declaration of a theme's rules, by what it applies to. */
const declarations = rules =>
  new Map(
    rules.flatMap(({component, when, state, declarations}) =>
      declarations.map(({property, kind, value}) => [JSON.stringify([component, when, state, property]), {kind, value}]),
    ),
  );

/** `exported` takes a theme and returns it as the Rust generator reads it. */
export function scaleSamples({defineTheme, themes, exported}) {
  const bases = new Map();
  return inputs.map(input => {
    const {base: name, ...values} = input;
    if (!bases.has(name)) bases.set(name, exported(themes[name]));
    const base = bases.get(name);
    const theme = exported(defineTheme({name: 'sample', ...(themes[name] && {extends: themes[name]}), ...values}));
    const sample = {input, tokens: {}, rules: {}};
    for (const [surface, side] of [['light', 'light'], ['dark', 'dark'], ['onDark', 'dark'], ['onLight', 'light']]) {
      const [before, after] = [base, theme].map(t => ({...t[side], ...t[surface]}));
      sample.tokens[surface] = Object.fromEntries(
        Object.keys(after)
          .filter(token => !same(before[token], after[token]))
          .map(token => [token, after[token].value]),
      );
      const [rulesBefore, rulesAfter] = [base, theme].map(t => declarations(t.components[surface] ?? t.components[side]));
      sample.rules[surface] = [...rulesAfter]
        .filter(([key, value]) => !same(rulesBefore.get(key), value))
        .map(([key, value]) => [...JSON.parse(key), value]);
    }
    return sample;
  });
}
