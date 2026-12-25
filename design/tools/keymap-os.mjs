// cbs19b: tuş yazımının işletim sistemine göre çevrilmesi. Kural tablosu KLAVYE.md › "Yazım ve Windows/Linux karşılıkları"
// tablosunun satırlarıdır (veri); tablonun "Örnek" sütunundaki her "mac → win" çifti selftest'te bu kurallarla yeniden üretilir
// (checkKlavyeExamples), yani belge ile kural ayrışırsa kırmızı olur.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const MODS = '⌃⌥⇧⌘';
const NAMES = { '↵': 'Enter', '⎋': 'Esc', '⌫': 'Backspace' };
const ARROWS = '←→↑↓';

/** Sırayla ilk uyan kural kazanır. mods: kümeyi tam eşler (⇧ ayrıca sayılmaz, Shift olarak eklenir); win: çıkan düzenleyiciler. */
export const RULES = [
  { row: '⌥⌘J (tek istisna)', mods: '⌥⌘', key: /^J$/, win: ['Ctrl', 'Alt'] },
  { row: '⌥⌘ + tuş', mods: '⌥⌘', win: ['Alt', 'Shift'] },
  { row: '⌃⌘ + ok', mods: '⌃⌘', key: /^[←→↑↓]$/, win: ['Ctrl', 'Alt', 'Shift'] },
  { row: '⌃⌘ + rakam', mods: '⌃⌘', win: ['Ctrl', 'Shift'] },
  { row: '⌘', mods: '⌘', win: ['Ctrl'] },
  { row: '⌥ (tek başına)', mods: '⌥', win: ['Alt'] },
  { row: '⌃ (tek başına)', mods: '⌃', win: ['Ctrl'] },
  { row: '⇧', mods: '⇧', win: ['Shift'] },
];
const ORDER = ['Ctrl', 'Alt', 'Shift'];

/** Tek tuş birleşimi ("⌥⌘J", "⌘⇧↵", "⌃`"): Windows/Linux yazımı. Düzenleyicisi yoksa olduğu gibi döner. */
export function toWin(label, rules = RULES) {
  const m = new RegExp(`^([${MODS}]+)(.+)$`).exec(label);
  if (!m) return label;
  const [, mods, key] = m;
  const base = [...new Set([...mods].filter(c => c !== '⇧'))].sort().join('');
  const shift = mods.includes('⇧');
  const want = [...base].sort().join('');
  let win = null;
  for (const r of rules) {
    if ([...r.mods].sort().join('') !== want) continue;
    if (r.key && !r.key.test(key)) continue;
    win = r.win; break;
  }
  if (!win) {
    if (base === '') win = []; // yalnız ⇧
    else throw new Error(`KLAVYE.md tablosunda karşılığı yok: ${label}`);
  }
  const set = new Set(win); if (shift) set.add('Shift');
  return [...ORDER.filter(x => set.has(x)), NAMES[key] || key].join('+');
}

/** Metindeki bütün mac tuşlarını çevirir (akorda ikinci tuş "⌘K D" olduğu gibi kalır: düz harf). */
export function textToWin(s, rules = RULES) {
  return s.replace(new RegExp(`[${MODS}]+(?:F\\d{1,2}|Esc|Tab|[A-Z0-9]|[↵←→↑↓⎋⌫\\[\\]\\\\.,/\`;'=-])`, 'g'), k => toWin(k, rules));
}

/** Tabloda "Örnek" çifti olmayan satırların (⌥⌘J istisnası, ⌃⌘ + ok) belgedeki kuralı; selftest'te bunlar da kurallarla üretilir. */
export const PROSE_EXAMPLES = [['⌥⌘J', 'Ctrl+Alt+J'], ['⌃⌘←', 'Ctrl+Alt+Shift+←'], ['⌃⌘→', 'Ctrl+Alt+Shift+→'], ['⌃⌘↑', 'Ctrl+Alt+Shift+↑'], ['⌃⌘↓', 'Ctrl+Alt+Shift+↓']];

/** KLAVYE.md'nin karşılık tablosundaki "X → Y" örnek çiftleri (Örnek sütunu). */
export function klavyeExamples(path = join(here, '..', 'KLAVYE.md')) {
  const md = readFileSync(path, 'utf8').replace(/\\\\/g, '\\').replace(/\\`/g, '`');
  const sec = md.split(/^## /m).find(s => s.startsWith('Yazım ve Windows/Linux karşılıkları'));
  if (!sec) throw new Error('KLAVYE.md: karşılık tablosu bulunamadı');
  const out = [];
  for (const line of sec.split('\n').filter(l => /^\|/.test(l) && !/^\|\s*-/.test(l)).slice(1)) {
    const ex = line.split(/(?<!\\)\|/).slice(1, -1)[2] || '';
    for (const m of ex.matchAll(/([⌃⌥⇧⌘][^\s→,]*(?: [A-Z])?) → ([^\s,;|]+(?: [A-Z](?![A-Za-z]))?)/g)) out.push([m[1].trim(), m[2].trim()]);
  }
  return out;
}

/** Her örnek çift için kuralların ürettiği ile belgedeki aynı mı; farklıların listesi döner. */
export function checkKlavyeExamples(rules = RULES, path) {
  const ex = [...klavyeExamples(path), ...PROSE_EXAMPLES];
  const bad = [];
  for (const [mac, win] of ex) {
    let got; try { got = mac.split(' ').map(p => toWin(p, rules)).join(' '); } catch (e) { got = String(e.message); }
    if (got !== win) bad.push(`${mac}: belge ${win}, kural ${got}`);
  }
  if (ex.length < 15) bad.push(`KLAVYE.md örnek çifti az bulundu (${ex.length}); ayrıştırma bozuk olabilir`);
  return bad;
}
