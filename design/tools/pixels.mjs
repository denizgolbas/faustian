// Ekranda gerçekten çizileni ölçer (DOM'dan hesaplamaz).
// Kontrast: sayfa iki kez çekilir, biri olduğu gibi, biri yalnız yazılar saydam (probes.HIDE_TEXT_CSS). İki çekim arasında
// değişen her piksel yazıya aittir; o pikselin yazılı hâli ile yazısız hâli arasındaki oran, yazının o noktadaki
// kontrastıdır. Maske, örtü, gölge, degrade, saydamlık ne varsa ikisine de aynı biçimde girer.
// Satır kutusu, satır yüksekliği genişliğinde dilimlere bölünür; her dilimde en iyi kaplanmış piksellerin oranı alınır
// (kenar yumuşatma oranı düşürür, gövde pikselleri gerçek rengi verir) ve en kötü dilim yazının sonucudur.
// Odak halkası: denetim odaksız ve :focus-visible zorlanmış olarak çekilir; değişen piksellerin önceki hâline oranı ≥ 3:1.
import { PNG } from 'pngjs';
import { textItems, HIDE_TEXT_CSS, focusSamples } from './probes.mjs';

const lin = c => { c /= 255; return c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4); };
const LUT = Float64Array.from({ length: 256 }, (_, i) => lin(i));
const lum = (d, i) => 0.2126 * LUT[d[i]] + 0.7152 * LUT[d[i + 1]] + 0.0722 * LUT[d[i + 2]];
export const ratioAt = (a, b, i) => { const x = lum(a, i), y = lum(b, i); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
export const diffAt = (a, b, i) => Math.max(Math.abs(a[i] - b[i]), Math.abs(a[i + 1] - b[i + 1]), Math.abs(a[i + 2] - b[i + 2]));

export const DSF = 2;
export const GLYPH = 10; // değişim eşiği (0-255): bunun altı yazı değil

function sliceRatio(A, B, W, x0, x1, y0, y1) {
  const vals = [];
  for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) {
    const i = (y * W + x) * 4;
    if (diffAt(A, B, i) >= GLYPH) vals.push(ratioAt(A, B, i));
  }
  if (vals.length < 12) return null; // nokta, virgül, harf kırıntısı: kenar yumuşatması yanıltır
  vals.sort((p, q) => q - p);
  return { r: vals[Math.min(vals.length - 1, Math.floor(vals.length * 0.08))], n: vals.length };
}

/** Sayfadaki her yazının çizilmiş kontrastı. Sayfa, DSF ölçekli bir bağlamda açık olmalı. */
export async function pixelContrast(page) {
  const { items, skipped } = await page.evaluate(textItems);
  const shotA = PNG.sync.read(await page.screenshot({ animations: 'disabled', caret: 'hide' }));
  const tag = await page.addStyleTag({ content: HIDE_TEXT_CSS });
  const shotB = PNG.sync.read(await page.screenshot({ animations: 'disabled', caret: 'hide' }));
  await tag.evaluate(n => n.remove());
  const W = shotA.width, H = shotA.height, A = shotA.data, B = shotB.data;
  const res = [];
  for (const it of items) {
    let worst = Infinity, glyphs = 0;
    for (const q of it.rects) {
      const x0 = Math.max(0, Math.floor(q.l * DSF)), x1 = Math.min(W, Math.ceil(q.r * DSF));
      const y0 = Math.max(0, Math.floor(q.t * DSF)), y1 = Math.min(H, Math.ceil(q.b * DSF));
      const step = Math.max(8, Math.round(Math.min(it.lh, q.b - q.t) * DSF * 1.2));
      const slices = [];
      for (let x = x0; x < x1; x += step) { const s = sliceRatio(A, B, W, x, Math.min(x1, x + step), y0, y1); if (s) slices.push(s); }
      if (!slices.length) continue;
      // çok az yazı pikseli olan dilimler (nokta, virgül kenarı) yanıltır: en dolu dilimin beşte birinden azı sayılmaz
      const top = Math.max(...slices.map(s => s.n));
      for (const s of slices) if (s.n >= top / 5) { worst = Math.min(worst, s.r); glyphs += s.n; }
    }
    // görünür alanda olduğu hâlde hiç yazı pikseli yok: yazı zeminle aynı renkte ya da üstü tamamen örtülmüş (ör. koyu gölge).
    // Harf ya da rakam içeriyorsa hata (oran 1); tek başına noktalama yanıltır, sayılmaz.
    if (!isFinite(worst)) { if (!it.ellipsized && /[\p{L}\p{N}]/u.test(it.text)) res.push({ text: it.text, sel: it.sel, kind: it.kind, min: it.min, px: it.px, ratio: 1, glyphs: 0 }); continue; }
    res.push({ text: it.text, sel: it.sel, kind: it.kind, min: it.min, px: it.px, ratio: Math.round(worst * 100) / 100, glyphs });
  }
  return { measured: res, skipped, candidates: items.length };
}

/** Odak halkası: türü başına bir denetim, CDP ile :focus-visible zorlanır, önce/sonra çekimi karşılaştırılır. */
export async function focusRing(page, cdp, max = 10) {
  const samples = await page.evaluate(focusSamples, max);
  if (!samples.length) return [];
  await cdp.send('DOM.enable'); await cdp.send('CSS.enable');
  const { root } = await cdp.send('DOM.getDocument', { depth: 0 });
  const out = [];
  for (const s of samples) {
    const clip = { x: s.x, y: s.y, width: s.w, height: s.h };
    const before = PNG.sync.read(await page.screenshot({ clip, animations: 'disabled', caret: 'hide' }));
    const { nodeId } = await cdp.send('DOM.querySelector', { nodeId: root.nodeId, selector: `[data-fchk="${s.i}"]` });
    if (!nodeId) continue;
    await cdp.send('CSS.forcePseudoState', { nodeId, forcedPseudoClasses: ['focus', 'focus-visible'] });
    const after = PNG.sync.read(await page.screenshot({ clip, animations: 'disabled', caret: 'hide' }));
    await cdp.send('CSS.forcePseudoState', { nodeId, forcedPseudoClasses: [] });
    const vals = [];
    for (let i = 0; i < before.data.length; i += 4) if (diffAt(before.data, after.data, i) >= GLYPH) vals.push(ratioAt(before.data, after.data, i));
    vals.sort((p, q) => q - p);
    // halka en az çevrenin yarısı kadar piksel değiştirmeli (2 px halka, DSF ölçekli çevre ≈ 4·(w+h))
    const perim = 2 * (s.w + s.h - 24) * DSF;
    const r = vals.length ? vals[Math.floor(vals.length * 0.2)] : 1;
    out.push({ text: s.text, changed: vals.length, need: Math.round(perim * 0.5), ratio: Math.round(r * 100) / 100, ok: vals.length >= perim * 0.5 && r >= 3 });
  }
  return out;
}
