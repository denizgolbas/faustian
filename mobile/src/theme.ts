// The phone page's colours (extension/media/remote/remote.css).
export const T = {
  bg: '#0b0b0d', raise: '#141417', card: '#1a1a1f', line: 'rgba(255,255,255,0.08)', line2: 'rgba(255,255,255,0.14)',
  text: '#ececf1', muted: '#a3a3ad', dim: '#6c6c77', ember: '#ff6a3d', emberHi: '#ff8f5e', ok: '#4cc38a', warn: '#f0b041', bad: '#ff5f57',
};

// The redesign's tokens (docs/plans/redesign/faustian.css and telefon.css): surfaces bg0 to bg4,
// lines, three text levels, ember for the one primary action, the states, the account colours and
// the route colours. Screens take their colours from here, never by hand.
export const C = {
  bg0: '#08080a', bg1: '#0e0e11', bg2: '#141418', bg3: '#1b1b21', bg4: '#23232a',
  line: 'rgba(255,255,255,0.06)', line2: 'rgba(255,255,255,0.1)', hair: 'rgba(255,255,255,0.04)',
  tx: '#ededf2', tx2: '#a3a3ad', tx3: '#6c6c78',
  ember: '#ff6a3d', ember2: '#ff8f5e', emberBtn: '#ff7c4c', emberSoft: 'rgba(255,106,61,0.12)', emberInk: '#1b0b04', emberGlow: 'rgba(255,106,61,0.7)',
  ok: '#3ddc97', okSoft: 'rgba(61,220,151,0.1)', okGlow: 'rgba(61,220,151,0.15)',
  wait: '#ffb547', waitSoft: 'rgba(255,181,71,0.12)', waitLine: 'rgba(255,181,71,0.28)', waitInk: '#1a0a04',
  err: '#ff6b6b', errSoft: 'rgba(255,107,107,0.12)', errLine: 'rgba(255,107,107,0.3)',
  info: '#6ea8fe', infoSoft: 'rgba(110,168,254,0.09)', infoLine: 'rgba(110,168,254,0.25)',
  idle: '#4a4a54',
  violet: '#a78bfa', teal: '#2dd4bf', blue: '#6ea8fe', pink: '#f472b6', lime: '#a3e635', amber: '#fbbf24',
  /** Routes and queued messages: lilac for Tailscale and the queue, sand for a computer in between. */
  lilac: '#c4b5fd', lilacSoft: 'rgba(196,181,253,0.09)', lilacLine: 'rgba(196,181,253,0.28)', lilacTag: 'rgba(196,181,253,0.13)',
  sand: '#f0c27b', sandSoft: 'rgba(240,194,123,0.13)',
  seq: '#8fb8ff',
  tabBar: 'rgba(10,10,12,0.94)',
  dimBg: 'rgba(0,0,0,0.55)',
};

/** The drawings' code font. */
export const MONO_FONT = 'Menlo';

/**
 * The drawings are made on a 326-point-wide screen; a phone is about 400 points wide. Sizes from
 * the drawings go through `z` so the screen keeps the drawing's proportions.
 */
export const z = (n: number) => Math.round(n * 1.23 * 2) / 2;

/** A colour at a given strength, as `color-mix` does in the drawings; violet when it is not a hex colour. */
export function tint(hex: string | null | undefined, alpha: number): string {
  const m = /^#?([0-9a-f]{6})$/i.exec(String(hex || ''));
  if (!m) { return `rgba(167,139,250,${alpha})`; }
  const n = parseInt(m[1], 16);
  return `rgba(${(n >> 16) & 255},${(n >> 8) & 255},${n & 255},${alpha})`;
}
// The drawn phone screens' colours and sizes (docs/plans/redesign/faustian.css and telefon.css),
// used by İşler, Hesaplar, Daha and their detail screens.
export const D = {
  bg0: '#08080a', bg1: '#0e0e11', bg2: '#141418', bg3: '#1b1b21', bg4: '#23232a',
  line: 'rgba(255,255,255,0.06)', line2: 'rgba(255,255,255,0.1)', line3: 'rgba(255,255,255,0.04)',
  tx: '#ededf2', tx2: '#a3a3ad', tx3: '#6c6c78', code: '#4a4a55',
  ember: '#ff6a3d', ember2: '#ff8f5e', emberSoft: 'rgba(255,106,61,0.12)', emberLine: 'rgba(255,106,61,0.5)', onEmber: '#1b0b04',
  ok: '#3ddc97', okSoft: 'rgba(61,220,151,0.1)', wait: '#ffb547', waitSoft: 'rgba(255,181,71,0.12)', waitLine: 'rgba(255,181,71,0.28)',
  err: '#ff6b6b', errSoft: 'rgba(255,107,107,0.12)', errLine: 'rgba(255,107,107,0.3)',
  info: '#8fb8ff', infoSoft: 'rgba(110,168,254,0.13)', pink: '#f0abfc', pinkSoft: 'rgba(240,171,252,0.12)',
  lilac: '#c4b5fd', lilacSoft: 'rgba(196,181,253,0.13)', violetSoft: 'rgba(167,139,250,0.08)', violetLine: 'rgba(167,139,250,0.3)',
  selected: 'rgba(110,168,254,0.16)', added: 'rgba(45,212,191,0.07)', removed: 'rgba(255,107,107,0.07)',
  toggleOff: '#8a8a94', dim: 'rgba(0,0,0,0.55)',
  /** The accounts' colours in the drawings, for an account the computer gives none. */
  accounts: ['#a78bfa', '#2dd4bf', '#f472b6', '#6ea8fe', '#a3e635', '#fbbf24'],
  mono: 'Menlo',
};
