// Belirteç çiftlerinin kontrastı (tokens.json contrastPairs). Çıktı: tablo; başarısızsa çıkış 1.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { parse, over, ratio } from './contrast.mjs';
const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const T = JSON.parse(readFileSync(process.env.FAUSTIAN_TOKENS_JSON || join(root, 'tokens', 'tokens.json'), 'utf8'));
// "$extends": bir temanın renklerini başka bir temadan miras al; "$" ile başlayan anahtarlar açıklamadır.
for (const [name, cols] of Object.entries(T.color)) {
  const base = cols.$extends ? T.color[cols.$extends] : {};
  T.color[name] = Object.fromEntries(Object.entries({ ...base, ...cols }).filter(([k]) => !k.startsWith('$')));
}
export function tokenContrast() {
  const rows = [];
  const P = T.contrastPairs;
  const push = (theme, kind, fg, bg, r, min) => rows.push({ theme, kind, fg, bg, ratio: r, min, ok: r >= min });
  for (const [theme, C] of Object.entries(T.color)) {
    const c = n => parse(C[n]);
    for (const grp of ['text', 'code', 'non-text']) {
      const g = P[grp];
      for (const fg of g.fg) for (const bg of g.bg) push(theme, grp, fg, bg, ratio(c(fg), c(bg)), g.min);
    }
    for (const [fg, soft] of P['on-soft'].pairs) for (const base of P['on-soft'].base)
      push(theme, 'on-soft', fg, `${soft}/${base}`, ratio(c(fg), over(c(soft), c(base))), P['on-soft'].min);
    const cd = P['code-on-diff'];
    for (const fg of cd.fg) for (const soft of cd.soft) for (const base of cd.base)
      push(theme, 'code-on-diff', fg, `${soft}/${base}`, ratio(c(fg), over(c(soft), c(base))), cd.min);
    const ti = P.tint;
    for (const fg of ti.fg) for (const base of ti.base) {
      const tint = { ...c(fg), a: ti.alpha };
      push(theme, 'tint', fg, `${fg}@${ti.alpha}/${base}`, ratio(c(fg), over(tint, c(base))), ti.min);
    }
    for (const [fg, bg] of P['on-fill'].pairs) push(theme, 'on-fill', fg, bg, ratio(c(fg), c(bg)), P['on-fill'].min);
  }
  return rows;
}
if (import.meta.url === `file://${process.argv[1]}`) {
  const rows = tokenContrast();
  const bad = rows.filter(r => !r.ok);
  for (const r of (process.argv.includes('--all') ? rows : bad)) console.log(`${r.ok ? 'ok ' : 'BAD'} ${r.theme.padEnd(5)} ${r.kind.padEnd(12)} ${r.fg.padEnd(10)} on ${r.bg.padEnd(24)} ${r.ratio.toFixed(2)} (min ${r.min})`);
  console.log(`${rows.length} çift, ${bad.length} başarısız`);
  process.exit(bad.length ? 1 : 0);
}
