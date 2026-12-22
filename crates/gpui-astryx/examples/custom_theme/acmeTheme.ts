// An app's own Astryx theme. After a change, from the repository's root:
//
//   cargo xtask theme crates/gpui-astryx/examples/custom_theme/acmeTheme.ts \
//     --out crates/gpui-astryx/examples/custom_theme/acme_theme.rs

import {defineTheme} from '@astryxdesign/core/theme';
import {neutralTheme} from '@astryxdesign/theme-neutral';

export const acmeTheme = defineTheme({
  name: 'acme',
  extends: neutralTheme,
  // Astryx derives the hover, muted, text and icon accents from this one.
  color: {accent: '#7C3AED'},
  radius: {base: 4, multiplier: 1.5},
  tokens: {
    '--color-background-body': ['#FAF7FF', '#120C1D'],
    // Follows the border's own value in each mode.
    '--color-border-control': 'var(--color-border-emphasized)',
  },
  components: {
    button: {
      base: {borderRadius: 'var(--radius-full)'},
      'variant:secondary': {
        ':hover': {backgroundColor: 'var(--color-accent-muted)'},
      },
    },
    card: {
      'variant:muted': {'--color-text-primary': 'var(--color-text-accent)'},
    },
  },
});
