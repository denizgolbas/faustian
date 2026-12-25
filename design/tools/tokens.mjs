// design/tokens/tokens.json → design/tokens.css. `--check`: dosya güncel değilse çık 1.
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
const root = join(dirname(fileURLToPath(import.meta.url)), '..');
// FAUSTIAN_TOKENS_JSON / FAUSTIAN_TOKENS_CSS: başka dosyayla çalış (selftest.mjs bozuk kopyayla dener)
const T = JSON.parse(readFileSync(process.env.FAUSTIAN_TOKENS_JSON || join(root, 'tokens', 'tokens.json'), 'utf8'));
// "$extends": bir temanın renklerini başka bir temadan miras al; "$" ile başlayan anahtarlar açıklamadır.
for (const [name, cols] of Object.entries(T.color)) {
  const base = cols.$extends ? T.color[cols.$extends] : {};
  T.color[name] = Object.fromEntries(Object.entries({ ...base, ...cols }).filter(([k]) => !k.startsWith('$')));
}
const L = [];
L.push('/* ÜRETİLDİ: design/tokens/tokens.json → node design/tools/tokens.mjs. Elle düzenlemeyin. */', ':root {');
L.push(`  --font-ui: ${T.font.ui};`, `  --font-mono: ${T.font.mono};`);
for (const [k, [s, lh]] of Object.entries(T.type)) L.push(`  --t-${k}: ${s}px; --lh-${k}: ${lh}px;`);
for (const [k, v] of Object.entries(T.weight)) L.push(`  --w-${k}: ${v};`);
for (const [k, v] of Object.entries(T.space)) L.push(`  --s${k}: ${v}px;`);
for (const [k, v] of Object.entries(T.radius)) L.push(`  --r-${k}: ${v}px;`);
for (const [k, v] of Object.entries(T.size)) L.push(`  --h-${k}: ${v}px;`);
for (const [k, v] of Object.entries(T.motion)) L.push(typeof v === 'number' ? `  --d-${k}: ${v}ms;` : `  --${k}: ${v};`);
L.push('}');
for (const [theme, cols] of Object.entries(T.color)) {
  L.push(theme === 'dark' ? ':root, [data-theme="dark"] {' : `[data-theme="${theme}"] {`, `  color-scheme: ${theme.startsWith('light') ? 'light' : 'dark'};`);
  for (const [k, v] of Object.entries(cols)) L.push(`  --${k}: ${v};`);
  L.push('}');
}
for (const [d, vals] of Object.entries(T.density)) {
  if (d.startsWith('$')) continue;
  L.push(`[data-density="${d}"] {`);
  for (const [k, v] of Object.entries(vals)) L.push(`  --h-${k}: ${v}px;`);
  L.push('}');
}
L.push('@media (prefers-reduced-motion: reduce) { :root { --d-hover: 0ms; --d-state: 0ms; --d-panel: 0ms; --d-layout: 0ms; --d-pulse: 0ms; } }');
L.push('[data-motion="reduce"] { --d-hover: 0ms; --d-state: 0ms; --d-panel: 0ms; --d-layout: 0ms; --d-pulse: 0ms; }');
const out = L.join('\n') + '\n';
const file = process.env.FAUSTIAN_TOKENS_CSS || join(root, 'tokens.css');
if (process.argv.includes('--check')) {
  let cur = ''; try { cur = readFileSync(file, 'utf8'); } catch {}
  if (cur !== out) { console.error('tokens.css güncel değil: node design/tools/tokens.mjs'); process.exit(1); }
  console.log('tokens.css güncel');
} else { writeFileSync(file, out); console.log('yazıldı: design/tokens.css'); }
