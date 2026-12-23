// Direction B ("focused and expressive"): the phone's design tokens, from
// docs/plans/redesign/phone-v2-B (b.css and README.md on branch design/phone-b). Screens take
// colours, type, spacing and shapes from here, never by hand.
import { createContext, useContext } from 'react';
import { Platform, useColorScheme } from 'react-native';

export type Palette = {
  bg: string; s1: string; s2: string; s3: string; s4: string;
  hair: string; hair2: string;
  tx: string; tx2: string; tx3: string;
  glass: string; glassLine: string;
  ok: string; wait: string; err: string; info: string;
  emberTx: string;
  add: string; del: string;
  accounts: { violet: string; teal: string; blue: string; pink: string };
  dark: boolean;
};

/** The brand: ember for the one forward action on a screen; dark text on it (about 7:1). */
export const EMBER = { base: '#ff6a3d', hi: '#ff8a5c', on: '#1c0903' } as const;

export const DARK: Palette = {
  bg: '#0a0a0c', s1: '#151518', s2: '#1d1d21', s3: '#27272c', s4: '#323238',
  hair: 'rgba(255,255,255,0.07)', hair2: 'rgba(255,255,255,0.12)',
  tx: '#f5f5f7', tx2: '#a7a7b0', tx3: '#74747e',
  glass: 'rgba(28,28,32,0.74)', glassLine: 'rgba(255,255,255,0.09)',
  ok: '#3ddc97', wait: '#ffb547', err: '#ff6b6b', info: '#6ea8fe',
  emberTx: '#ff7a4f',
  add: 'rgba(61,220,151,0.12)', del: 'rgba(255,107,107,0.12)',
  accounts: { violet: '#a78bfa', teal: '#2dd4bf', blue: '#6ea8fe', pink: '#f472b6' },
  dark: true,
};

export const LIGHT: Palette = {
  bg: '#f5f4f1', s1: '#ffffff', s2: '#ffffff', s3: '#ecebe7', s4: '#e2e1dc',
  hair: 'rgba(20,16,12,0.07)', hair2: 'rgba(20,16,12,0.12)',
  tx: '#16151a', tx2: '#5f5e66', tx3: '#8d8c94',
  glass: 'rgba(255,255,255,0.78)', glassLine: 'rgba(20,16,12,0.07)',
  ok: '#0f9a63', wait: '#b36d00', err: '#d33a3a', info: '#2f6fdb',
  emberTx: '#c8461c',
  add: 'rgba(15,154,99,0.1)', del: 'rgba(211,58,58,0.09)',
  accounts: { violet: '#7b5cf0', teal: '#0e9c8c', blue: '#2f6fdb', pink: '#d93d8c' },
  dark: false,
};

/** A part of the screen that keeps one palette whatever the theme (the camera is always dark). */
export const PaletteScope = createContext<Palette | null>(null);

/** The palette for the system's light or dark setting (or the PaletteScope around). */
export function usePalette(): Palette {
  const scheme = useColorScheme();
  const forced = useContext(PaletteScope);
  return forced || (scheme === 'light' ? LIGHT : DARK);
}

/** SF Pro Rounded on iOS for titles and numbers; the system font elsewhere. */
const ROUND = Platform.select({ ios: 'ui-rounded', default: undefined });
const MONO = Platform.select({ ios: 'ui-monospace', default: 'monospace' });

/** The type scale (size / line height / weight), README "Type". */
export const TYPE = {
  d1: { fontSize: 34, lineHeight: 40, fontWeight: '700', fontFamily: ROUND },
  t1: { fontSize: 28, lineHeight: 34, fontWeight: '700', fontFamily: ROUND },
  t2: { fontSize: 22, lineHeight: 28, fontWeight: '600', fontFamily: ROUND },
  section: { fontSize: 20, lineHeight: 26, fontWeight: '600', fontFamily: ROUND },
  hl: { fontSize: 17, lineHeight: 22, fontWeight: '600' },
  bd: { fontSize: 17, lineHeight: 24, fontWeight: '400' },
  co: { fontSize: 16, lineHeight: 22, fontWeight: '400' },
  sub: { fontSize: 15, lineHeight: 20, fontWeight: '400' },
  fn: { fontSize: 13, lineHeight: 18, fontWeight: '400' },
  cmd: { fontSize: 16, lineHeight: 22, fontWeight: '500', fontFamily: MONO },
  diff: { fontSize: 13.5, lineHeight: 20, fontWeight: '500', fontFamily: MONO },
} as const;

/** 4 pt grid; README "Spacing and shape". */
export const SPACE = { margin: 20, cardPad: 20, cardGap: 14, sectionTop: 30, unit: 4 } as const;
export const RADIUS = { card: 26, sheet: 46, group: 22, button: 17, buttonSm: 15, avatar: 15 } as const;
export const HEIGHT = { button: 52, sheetButton: 56, buttonSm: 44, touch: 44 } as const;

/** Letter spacing of each type token, in points (b.css's `em` values at each size). */
export const TRACK = { d1: -0.85, t1: -0.56, t2: -0.33, section: -0.3, body: -0.17 } as const;

/** Raised surfaces: the 1 pt highlight on top and the soft shadow (b.css `--lift`, `--shadow`). */
export function shadowOf(p: Palette): string {
  return p.dark
    ? 'inset 0 1px 0 rgba(255,255,255,0.045), 0 1px 2px rgba(0,0,0,0.45), 0 18px 36px -18px rgba(0,0,0,0.7)'
    : 'inset 0 1px 0 rgba(255,255,255,0.9), 0 1px 2px rgba(40,30,20,0.06), 0 14px 30px -16px rgba(40,30,20,0.22)';
}

/** The floating glass parts (tab bar, live strip, composer): highlight and drop shadow. */
export function glassShadowOf(p: Palette): string {
  return p.dark
    ? 'inset 0 1px 0 rgba(255,255,255,0.045), 0 12px 30px -12px rgba(0,0,0,0.6)'
    : 'inset 0 1px 0 rgba(255,255,255,0.9), 0 10px 30px -14px rgba(40,30,20,0.35)';
}

/** `color-mix(in srgb, a t, b)`: two #rrggbb colours mixed, `t` of the first. */
export function mix(a: string, b: string, t: number): string {
  const pa = rgbOf(a);
  const pb = rgbOf(b);
  if (!pa || !pb) { return a; }
  const c = pa.map((v, i) => Math.round(v * t + pb[i] * (1 - t)));
  return `#${c.map((v) => v.toString(16).padStart(2, '0')).join('')}`;
}

/** A #rrggbb colour at an opacity. */
export function alpha(hex: string, a: number): string {
  const p = rgbOf(hex);
  return p ? `rgba(${p[0]},${p[1]},${p[2]},${a})` : hex;
}

function rgbOf(hex: string): number[] | null {
  const m = /^#?([0-9a-f]{6})$/i.exec(String(hex || ''));
  if (!m) { return null; }
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/**
 * An account's colour in this theme: the four account colours of the drawings take their light
 * values in the light theme; any other colour the computer gives is used as it is.
 */
export function accountColor(color: string | null | undefined, p: Palette): string {
  const c = String(color || '').toLowerCase();
  const key = (Object.keys(DARK.accounts) as (keyof Palette['accounts'])[]).find((k) => DARK.accounts[k] === c || LIGHT.accounts[k] === c);
  if (key) { return p.accounts[key]; }
  return /^#[0-9a-f]{6}$/.test(c) ? c : p.accounts.violet;
}
