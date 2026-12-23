// An app's own Astryx theme. After a change, from the repository's root:
//
//   cargo xtask theme crates/gpui-asterism/examples/custom_theme/acmeTheme.ts \
//     --out crates/gpui-asterism/examples/custom_theme/acme_theme.rs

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
    calendar: {
      'mode:range': {backgroundColor: '#010203'},
    },
    'calendar-day': {
      base: {borderRadius: '3px'},
      'marker:today-only': {backgroundColor: '#040506'},
      selected: {backgroundColor: '#070809'},
    },
    'calendar-nav': {
      'nav:next': {backgroundColor: '#0A0B0C'},
    },
    'calendar-range': {
      start: {backgroundColor: '#0D0E0F'},
    },
    'calendar-range-preview': {
      end: {backgroundColor: '#101112'},
    },
    'date-input': {
      base: {borderColor: '#131415'},
    },
    'date-input-toggle-icon': {
      base: {color: '#161718'},
    },
    'date-range-input': {
      base: {borderColor: '#191A1B'},
    },
    'date-range-input-toggle-icon': {
      'state:expanded': {color: '#1C1D1E'},
    },
    'date-range-input-presets': {
      base: {backgroundColor: '#1F2021'},
    },
    'date-range-input-preset': {
      selected: {backgroundColor: '#222324'},
      disabled: {backgroundColor: '#252627'},
    },
    'time-input': {
      base: {borderColor: '#28292A'},
    },
    'date-time-input': {
      base: {backgroundColor: '#2B2C2D'},
    },
    'date-time-input-date-segment': {
      base: {borderColor: '#2E2F30'},
    },
    'date-time-input-time-segment': {
      base: {borderColor: '#313233'},
    },
    'date-time-input-toggle-icon': {
      'state:collapsed': {color: '#343536'},
      'state:expanded': {color: '#373839'},
    },
    'date-time-input-clock-icon': {
      base: {color: '#3A3B3C'},
    },
    'date-time-input-time-listbox': {
      base: {backgroundColor: '#3D3E3F'},
    },
    'date-time-input-time-option': {
      base: {backgroundColor: '#404142', borderRadius: '3px'},
    },
  },
});
