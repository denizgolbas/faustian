// The redesign's tokens for the project screens (docs/plans/redesign/faustian.css, telefon.css and
// 10b-telefon-projeler.html). The same names and values as the shared `C`, `z` and `tint` that the
// foundation adds to src/theme.ts; kept here until that lands, so these screens never write a
// colour by hand. When it does, this file becomes `export { C, z, tint } from '../theme'` plus the
// project-only tokens below.

export const C = {
  bg0: '#08080a', bg1: '#0e0e11', bg2: '#141418', bg3: '#1b1b21', bg4: '#23232a',
  line: 'rgba(255,255,255,0.06)', line2: 'rgba(255,255,255,0.1)', hair: 'rgba(255,255,255,0.04)',
  tx: '#ededf2', tx2: '#a3a3ad', tx3: '#6c6c78',
  ember: '#ff6a3d', ember2: '#ff8f5e', emberSoft: 'rgba(255,106,61,0.12)', emberInk: '#1b0b04',
  ok: '#3ddc97', okSoft: 'rgba(61,220,151,0.1)', okInk: '#1a3a2a',
  wait: '#ffb547', waitSoft: 'rgba(255,181,71,0.12)', waitLine: 'rgba(255,181,71,0.28)',
  err: '#ff6b6b', errSoft: 'rgba(255,107,107,0.12)',
  info: '#6ea8fe', infoSoft: 'rgba(110,168,254,0.06)', infoLine: 'rgba(110,168,254,0.3)',
  violet: '#a78bfa', teal: '#2dd4bf', blue: '#6ea8fe', pink: '#f472b6', lime: '#a3e635', amber: '#fbbf24',
  sand: '#f0c27b', sandSoft: 'rgba(240,194,123,0.13)',
  seq: '#8fb8ff', seqSoft: 'rgba(110,168,254,0.13)',
  tabBar: 'rgba(10,10,12,0.96)',
};

/** Project-only tokens: the parts of a progress bar, and the soft fills of the status tags. */
export const PC = {
  /** Bars and rings: accepted, in review, at work, waiting for you, still to do. */
  barOk: C.ok, barReview: C.violet, barRun: '#4ea3ff', barYou: C.wait, barTodo: C.bg4,
  revText: '#8fb8ff', revSoft: 'rgba(110,168,254,0.13)',
  emberLine: 'rgba(255,106,61,0.5)', emberFaint: 'rgba(255,106,61,0.04)', emberCmt: 'rgba(255,106,61,0.35)',
  /** The review's mock pages are drawn on paper. */
  paper: '#f4f2ee', ink: '#222222', inkSoft: '#bbbbbb', inkMuted: '#555555',
  addBg: 'rgba(61,220,151,0.1)', delBg: 'rgba(255,107,107,0.1)', lineNo: '#4a4a55',
};

/** The drawings' code font. */
export const MONO = 'Menlo';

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
