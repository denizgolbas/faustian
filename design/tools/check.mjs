// Tasarım denetimi (k4asqg). Görünmez Chromium; pencere açmaz.
//  1. tokens.css, tokens/tokens.json ile aynı mı (üretim güncel mi)
//  2. belirteç çiftlerinin kontrastı (WCAG 2.2 AA; tokens/tokens.json contrastPairs)
//  3. her ekran × durum × tema × dil için:
//     a. axe-core: WCAG 2.2 A/AA kuralları (ad, rol, kontrast…)
//     b. erişilebilirlik ağacı: etkileşimli her düğümün boş olmayan adı var
//     c. çizilmiş kontrast: her yazı, ekran görüntüsünden ölçülür (pixels.mjs; maske, örtü, gölge dahil)
//     d. kırpma ve taşma: metin kabından taşıp kesilmez, dikeyde kesilmez, denetimin dışına taşmaz; eylem adı kesilmez
//     e. klavye yapısı: pozitif tabindex yok, kip açıkken arkası inert, bileşik denetimde tek Tab durağı, F6 bölge sırası
//     g. tuşlar: ekranda gösterilen her tuş (kbd, aria-keyshortcuts, düğme yazısı ve düz yazıdaki ⌘⌥⌃⇧ ya da Ctrl/Alt/Shift dizileri)
//        KLAVYE.md'nin tuş tablolarında var; aria-keyshortcuts görünen tuşun karşılığı
//     f. odak halkası: türü başına bir denetimde :focus-visible çizilir ve zemine göre ≥ 3:1 (koyu·TR, açık·EN, sıcak)
// Çıktı: design/denetim/sonuc.json, OZET.md, ADLAR.md. Hata varsa çıkış 1. Denetimin kendisi selftest.mjs ile sınanır.
// Kullanım: node check.mjs [--screen a,b] [--lang tr,en,pseudo] [--quick]   (--quick: yalnız koyu+TR ve açık+EN)
import { chromium } from 'playwright';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { dirname, join } from 'node:path';
import { createRequire } from 'node:module';
import { catalogue, open, url } from './shoot.mjs';
import { clipCheck, keyCheck, keyLabels, keyMentions } from './probes.mjs';
import { pixelContrast, focusRing, DSF } from './pixels.mjs';
import { tokenContrast } from './token-contrast.mjs';
import { forceStates, catalogueAudit, loadComponents } from './catalogue.mjs';
import { lintComponents } from './lint-components.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const design = join(here, '..');
const require = createRequire(import.meta.url);
const axeSource = readFileSync(require.resolve('axe-core/axe.min.js'), 'utf8');
const bundledFontCss = () => {
  const f = n => pathToFileURL(join(here, 'fonts', n)).href;
  return `@font-face{font-family:"Noto Sans";src:url("${f('NotoSans-VF.woff')}") format("woff");font-weight:100 900}
@font-face{font-family:"Noto Sans Mono";src:url("${f('NotoSansMono-VF.woff')}") format("woff");font-weight:100 900}
@font-face{font-family:"Noto Sans Math";src:url("${f('NotoSansMath-arrows.woff')}") format("woff");font-weight:100 900}
:root{--font-ui:"Noto Sans","Noto Sans Math",sans-serif;--font-mono:"Noto Sans Mono","Noto Sans Math",monospace}`;
};
const arg = n => { const i = process.argv.indexOf('--' + n); return i > 0 ? process.argv[i + 1] : undefined; };
const quick = process.argv.includes('--quick');
// KLAVYE.md'nin uygulama tuşları: yalnız tuş tablolarından ve tuş listelerinden okunur ("Her yerde", "Ajanlar ve düzen",
// "Kartlar…" tablolarının ilk sütunu, "Ekrana özgü tuşlar" tablosunun Tuş sütunu, ayrılmış ve tek harfli tuş listeleri).
// Belgede yalnız "kullanılmaz", "VS Code'un kalır" ya da plan farkı olarak geçen bir tuş (⌘0, ⌥⌘D, ⌘⇧K…) burada yoktur.
// Markdown kaçışları çözülür, aralıklar ("⌘1 … ⌘9", "⌃⌘1…7") ve "⌃⌘ + ok" tek tek açılır.
export function klavyeKeys(path = process.env.FAUSTIAN_KLAVYE_MD || join(design, 'KLAVYE.md')) {
  const md = readFileSync(path, 'utf8').replace(/\\\\/g, '\\').replace(/\\`/g, '`');
  const parts = [];
  for (const sec of md.split(/^## /m)) {
    const title = sec.split('\n', 1)[0].trim();
    const rows = sec.split('\n').filter(l => /^\|/.test(l) && !/^\|\s*-/.test(l)).map(l => l.split(/(?<!\\)\|/).slice(1, -1).map(c => c.trim()));
    if (title === 'Katmanlar') parts.push(...sec.split('\n').filter(l => /^\*\*(Ayrılmış|Tek harfli) tuşlar\*\*/.test(l)).map(l => l.replace(/\([^)]*\)/, '')));
    else if (/^(Her yerde|Ajanlar ve düzen|Kartlar)/.test(title)) parts.push(...rows.slice(1).map(r => r[0]));
    else if (title === 'Ekrana özgü tuşlar') parts.push(...rows.slice(1).map(r => r[1] || ''));
  }
  let s = parts.join('\n');
  const extra = [];
  s.replace(/([⌃⌥⇧⌘]*)(\d)\s*[…–]\s*([⌃⌥⇧⌘]*)(\d)/g, (m, a, x, b, y) => { for (let i = +x; i <= +y; i++) extra.push(a + i); return m; });
  s.replace(/([⌃⌥⇧⌘]+) \+ ok/g, (m, a) => { for (const k of '←→↑↓') extra.push(a + k); return m; });
  return s + '\n' + extra.join(' ');
}
const KEYS = klavyeKeys();
const reEsc = x => x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const has = (a, text) => new RegExp(`(?<![⌃⌥⇧⌘A-Za-z0-9])${reEsc(a)}(?![A-Za-z0-9⌃⌥⇧⌘])`).test(text);
/** Windows/Linux yazımı (Ctrl+Shift+P) → KLAVYE.md'nin karşılık tablosuna göre olası macOS tuşları. */
export function macCandidates(win) {
  const p = win.split('+'); const key = p.pop(); const m = new Set(p.map(x => ({ Cmd: 'Ctrl', Option: 'Alt' })[x] || x));
  const K = ({ Enter: '↵', Esc: 'Esc', Space: '␣' })[key] || key;
  const c = [];
  if (m.has('Ctrl') && m.has('Alt') && m.has('Shift')) c.push('⌃⌘' + K);
  else if (m.has('Ctrl') && m.has('Alt')) c.push('⌥⌘' + K);
  else if (m.has('Alt') && m.has('Shift')) c.push('⌥⌘' + K);
  else if (m.has('Ctrl') && m.has('Shift')) c.push((/^\d$/.test(K) ? '⌃⌘' : '⌘⇧') + K, '⌃⇧' + K);
  else if (m.has('Ctrl')) c.push('⌘' + K, '⌃' + K);
  else if (m.has('Alt')) c.push('⌥' + K);
  else if (m.has('Shift')) c.push('⇧' + K);
  return c;
}
/** Gösterilen bir tuş KLAVYE.md'nin tuş tablolarında mı ("⌥⌘→ / ⌥⌘←", "⌘1…⌘9" gibi seçenek ve aralıklar tek tek). */
export function inKlavye(label, text = KEYS) {
  const alts = label.split(/\s+\/\s+|\s*·\s*|…/).map(x => x.trim()).filter(Boolean);
  return alts.length > 0 && alts.every(a => has(a, text) || (/\+/.test(a) && macCandidates(a).some(c => has(c, text))));
}
const INTERACTIVE = new Set(['button', 'link', 'textbox', 'searchbox', 'checkbox', 'radio', 'switch', 'tab', 'menuitem', 'menuitemcheckbox', 'menuitemradio', 'option', 'combobox', 'slider', 'spinbutton', 'treeitem', 'listbox', 'gridcell']);

/** Sözde dil sayfası gerçekten çevrilmiş mi: köşeli parantezli, aksanlı metin var. */
export const pseudoTranslated = page => page.evaluate(() => /\[[^\]]*[À-ž][^\]]*~[^\]]*\]/.test(document.body.innerText));

export async function newAuditPage(browser) {
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: DSF, reducedMotion: 'reduce' });
  const page = await ctx.newPage();
  return { page, cdp: await ctx.newCDPSession(page) };
}

/** Bir sayfanın bütün denetimleri. o.pixels: çizilmiş kontrast; o.focus: odak halkası. */
export async function auditPage(page, cdp, o = { pixels: true, focus: false }) {
  // katalog sayfası: üzerinde, basılı ve odak durumları gerçek CSS durumu olarak zorlanır (tools/catalogue.mjs)
  if (o.catalogue) await forceStates(page, cdp);
  await page.addScriptTag({ content: axeSource });
  const axe = await page.evaluate(async () => {
    const r = await window.axe.run(document, {
      runOnly: { type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'] },
      resultTypes: ['violations', 'incomplete'],
    });
    const pick = v => ({ id: v.id, impact: v.impact, help: v.help, nodes: v.nodes.slice(0, 6).map(n => ({ target: n.target.join(' '), summary: (n.failureSummary || '').split('\n').slice(0, 3).join(' ') })), count: v.nodes.length });
    return { violations: r.violations.map(pick), incomplete: r.incomplete.filter(v => v.id === 'color-contrast').map(pick) };
  });
  const { nodes } = await cdp.send('Accessibility.getFullAXTree');
  const controls = [];
  const unnamed = [];
  for (const n of nodes) {
    if (n.ignored) continue;
    const role = n.role && n.role.value;
    if (!INTERACTIVE.has(role)) continue;
    const name = (n.name && n.name.value || '').trim();
    controls.push({ role, name });
    if (!name) unnamed.push({ role, backend: n.backendDOMNodeId });
  }
  const clip = await page.evaluate(clipCheck);
  const keys = await page.evaluate(keyCheck);
  const keymap = await page.evaluate(keyLabels);
  keymap.mentions = await page.evaluate(keyMentions);
  const regions = await page.evaluate(() => [...document.querySelectorAll('[data-region]')].map(e => `${e.dataset.region}:${e.getAttribute('aria-label') || e.tagName}`));
  const px = o.pixels ? await pixelContrast(page) : { measured: [], skipped: {}, candidates: 0 };
  const focus = o.focus && !o.catalogue ? await focusRing(page, cdp) : [];
  const cat = o.catalogue ? await catalogueAudit(page, cdp, o.catalogue.group) : null;
  return { axe, controls, unnamed, clip, keys, keymap, regions, px, focus, cat };
}

/** Bir sayfanın sonucundan hata satırları. */
export function pageFailures(r, where) {
  const f = [];
  for (const v of r.axe.violations) f.push({ where, kind: 'axe', what: `axe ${v.id} ×${v.count}: ${v.nodes.map(n => n.target).join(' | ')}`, detail: v.nodes.map(n => n.summary).join(' / ') });
  for (const u of r.unnamed) f.push({ where, kind: 'ad', what: `adsız ${u.role}` });
  for (const m of r.px.measured) if (!(m.ratio >= m.min)) f.push({ where, kind: 'kontrast', what: `kontrast (çizilmiş) ${m.ratio} < ${m.min}: "${m.text}"`, detail: m.sel });
  for (const c of r.clip) f.push({ where, kind: 'kırpma', what: `kırpma: ${c.why}: "${c.text}" (${c.cls})` });
  for (const k of r.keys) f.push({ where, kind: 'klavye', what: `klavye: ${k.why}: "${k.text}"` });
  for (const l of [...r.keymap.shown, ...r.keymap.ariaOnly]) if (!inKlavye(l)) f.push({ where, kind: 'tuş', what: `tuş KLAVYE.md'nin tuş tablolarında yok: "${l}"` });
  for (const k of new Set(r.keymap.mentions.map(m => m.key))) if (!inKlavye(k)) f.push({ where, kind: 'tuş', what: `yazıda geçen tuş KLAVYE.md'nin tuş tablolarında yok: "${k}" (${r.keymap.mentions.find(m => m.key === k).ctx})` });
  for (const m of r.keymap.mismatch) f.push({ where, kind: 'tuş', what: `aria-keyshortcuts görünen tuşla aynı değil: "${m.label}" → ${m.aria} (olmalı ${m.want}): "${m.text}"` });
  if (r.cat) for (const x of r.cat.failures) f.push({ where: `${where}: ${x.where}`, kind: x.kind, what: x.what });
  for (const x of r.focus) if (!x.ok) f.push({ where, kind: 'odak', what: `odak halkası: oran ${x.ratio} (≥ 3), değişen piksel ${x.changed}/${x.need}: "${x.text}"` });
  return f;
}

async function main() {
  const failures = [];
  // 1-2. belirteçler
  try { execFileSync(process.execPath, [join(here, 'tokens.mjs'), '--check'], { stdio: 'pipe' }); } catch (e) { failures.push({ where: 'tokens', what: 'tokens.css güncel değil' }); }
  for (const x of lintComponents(loadComponents())) failures.push({ where: x.where, kind: x.kind, what: x.what });
  const tc = tokenContrast();
  for (const r of tc.filter(r => !r.ok)) failures.push({ where: `tokens/${r.theme}`, what: `${r.fg} / ${r.bg} = ${r.ratio.toFixed(2)} < ${r.min}` });

  const browser = await chromium.launch({ headless: true });
  const page0 = await open(browser);
  const cat = await catalogue(page0);
  await page0.close();
  const only = arg('screen') ? arg('screen').split(',') : null;
  const jobs = [];
  for (const s of cat) {
    if (only && !only.includes(s.id)) continue;
    const warmStates = s.id === 'katalog' ? s.states : ['normal'];
    // sözde dil (v57vpn, UI-1.29): İngilizce metin aksanlı ve %40 uzun; yalnız koyu temada, kırpma ve taşma denetimi dahil
    for (const state of s.states) for (const theme of ['dark', 'light']) for (const lang of ['tr', 'en', 'pseudo']) {
      if (lang === 'pseudo' && theme !== 'dark') continue;
      if (arg('lang') && !arg('lang').split(',').includes(lang)) continue;
      if (quick && !((theme === 'dark' && lang === 'tr') || (theme === 'light' && lang === 'en'))) continue;
      jobs.push({ screen: s.id, no: s.no, title: s.title, state, theme, lang, ...(lang === 'pseudo' ? { info: true, pseudo: true } : {}) });
    }
    // renk varyantı B (sıcak grafit): her ekranın normal durumu da denetlenir
    if (!quick && !arg("lang")) for (const state of warmStates) jobs.push({ screen: s.id, no: s.no, title: s.title, state, theme: 'dark-warm', lang: 'tr' });
    // yüksek karşıtlık (v57vpn, UI-1.3): her ekran, her durum, koyu YK·TR ve açık YK·EN; piksellerden kontrast dahil
    if (!quick && !arg('lang')) for (const state of s.states) for (const [theme, lang] of [['dark-hc', 'tr'], ['light-hc', 'en']]) jobs.push({ screen: s.id, no: s.no, title: s.title, state, theme, lang });
    // ray sağda: DOM sırası (Tab ve F6) ekrandaki sırayla aynı olmalı
    if (!quick && !arg("lang") && s.id === 'ajanlar') jobs.push({ screen: s.id, no: s.no, title: s.title, state: 'normal', theme: 'dark', lang: 'tr', extra: 'rail=right' });
    // ince ray (mciqm9, WCAG 2.5.3): sohbet satırının adı görünen avatar harfleriyle başlar (axe label-content-name-mismatch)
    if (!quick && !arg("lang") && s.id === 'ajanlar') for (const [theme, lang] of [['dark', 'tr'], ['light', 'en']]) jobs.push({ screen: s.id, no: s.no, title: s.title, state: 'normal', theme, lang, extra: 'rail=mini' });
    // bilgi amaçlı (kırmızı yapmaz, OZET.md'de sayılır): büyük yazı (%125) ve sıkı yoğunluk, normal durum, koyu, TR
    if (!quick && !arg("lang")) for (const extra of ['scale=125', 'density=compact']) jobs.push({ screen: s.id, no: s.no, title: s.title, state: warmStates[0], theme: 'dark', lang: 'tr', extra, info: true });
  }
  const results = [];
  const W = 4;
  let i = 0;
  await Promise.all(Array.from({ length: W }, async () => {
    const { page, cdp } = await newAuditPage(browser);
    while (i < jobs.length) {
      const j = jobs[i++];
      await page.goto(url(`screen=${j.screen}&state=${j.state}&theme=${j.theme}&lang=${j.lang}${j.extra ? '&' + j.extra : ''}`));
      await page.waitForSelector('body[data-ready="1"]');
      // sözde dil sayfaları: sistem yazı tipi yerine pakete konan Noto Sans (tools/fonts), böylece kırpma listesi işletim sistemine bağlı olmaz
      if (j.pseudo) { await page.addStyleTag({ content: bundledFontCss() }); await page.evaluate(() => document.fonts.ready.then(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))))); }
      const focus = !j.info && ((j.theme === 'dark' && j.lang === 'tr') || (j.theme === 'light' && j.lang === 'en') || j.theme === 'dark-warm');
      const r = await auditPage(page, cdp, { pixels: !j.info, focus, catalogue: j.screen === 'katalog' && !j.info ? { group: j.state } : null });
      if (j.pseudo) r.pseudoOk = await pseudoTranslated(page);
      results.push({ ...j, ...r });
    }
    await page.close();
  }));
  await browser.close();
  results.sort((a, b) => (a.no + a.screen + a.state + a.theme + a.lang).localeCompare(b.no + b.screen + b.state + b.theme + b.lang));

  // Sözde dil (UI-1.29): bilinen kırpmalar design/i18n/pseudo-known.json'da tek tek yazılıdır; listede olmayan YENİ kırpma kırmızıdır
  // (sayı değil liste: biri düzelirken başkası çıkarsa yeşil kalmaz). Çevrilmeyen sayfa her zaman kırmızı.
  const pseudo = results.filter(r => r.pseudo);
  const keyOf = (r, c) => `${r.screen}/${r.state}|${c.why}|${c.text}`;
  const pseudoRows = pseudo.flatMap(r => r.clip.map(c => ({ key: keyOf(r, c), screen: r.screen, state: r.state, why: c.why, text: c.text, cls: c.cls, px: c.px })));
  const known = new Set(process.env.FAUSTIAN_PSEUDO_KNOWN !== undefined ? JSON.parse(process.env.FAUSTIAN_PSEUDO_KNOWN) : JSON.parse(readFileSync(join(design, 'i18n', 'pseudo-known.json'), 'utf8')).entries);
  const fresh = pseudoRows.filter(x => !known.has(x.key));
  // tam koşuda artık görülmeyen kayıt da kırmızı: bayat kayıt silinir (yoksa aynı kırpma geri geldiğinde gizlenir)
  const complete = !only && !quick && (!arg('lang') || arg('lang').split(',').includes('pseudo'));
  const seen = new Set(pseudoRows.map(x => x.key));
  const stale = complete ? [...known].filter(k => !seen.has(k)) : [];
  for (const k of stale) failures.push({ where: 'sözde dil', what: `bilinenler listesinde artık görülmeyen kayıt (silin): ${k}` });
  for (const r of pseudo) if (!r.pseudoOk) failures.push({ where: `${r.screen}/${r.state}/pseudo`, what: 'sözde dil çevrilmedi (metin köşeli parantezli ve aksanlı değil)' });
  for (const x of fresh) failures.push({ where: `${x.screen}/${x.state}/pseudo`, what: `sözde dilde YENİ kırpma (${x.px} px): ${x.why}: "${x.text}" (${x.cls}); düzeltin ya da bilinenlere yazın (design/i18n/pseudo-known.json)` });
  if (process.env.FAUSTIAN_PSEUDO_LIST) writeFileSync(process.env.FAUSTIAN_PSEUDO_LIST, JSON.stringify(pseudoRows, null, 1));
  if (!arg('lang') || arg('lang').includes('pseudo')) {
    for (const x of pseudoRows) console.log(`SÖZDE ${x.key} (${x.cls}) ${x.px}px`);
    console.log(`sözde dil: ${pseudo.length} sayfa, ${pseudoRows.length} kırpılan metin, ${fresh.length} yeni, ${stale.length} bayat, ${known.size} bilinen`);
  }
  const info = results.filter(r => r.info && !r.pseudo);
  const warnings = info.flatMap(r => pageFailures(r, `${r.screen}/${r.extra}`).map(f => `${f.where}: ${f.what}`));
  results.splice(0, results.length, ...results.filter(r => !r.info));
  for (const r of results) failures.push(...pageFailures(r, `${r.screen}/${r.state}/${r.theme}/${r.lang}${r.extra ? '/' + r.extra : ''}`));

  const outDir = join(design, 'denetim');
  mkdirSync(outDir, { recursive: true });
  const summary = {
    pages: results.length,
    controls: results.reduce((s, r) => s + r.controls.length, 0),
    unnamed: results.reduce((s, r) => s + r.unnamed.length, 0),
    axeViolations: results.reduce((s, r) => s + r.axe.violations.reduce((x, v) => x + v.count, 0), 0),
    axeContrastIncomplete: results.reduce((s, r) => s + r.axe.incomplete.reduce((x, v) => x + v.count, 0), 0),
    textsMeasured: results.reduce((s, r) => s + r.px.measured.length, 0),
    textsMinRatioOverNeed: (v => (isFinite(v) ? v.toFixed(2) : '—'))(Math.min(...results.flatMap(r => r.px.measured.map(m => m.ratio / m.min * 4.5)))),
    textsBelowAA: results.reduce((s, r) => s + r.px.measured.filter(m => !(m.ratio >= m.min)).length, 0),
    textsNotMeasured: results.reduce((s, r) => { for (const [k, v] of Object.entries(r.px.skipped || {})) s[k] = (s[k] || 0) + v; return s; }, {}),
    focusRingsChecked: results.reduce((s, r) => s + r.focus.length, 0),
    focusRingsFailed: results.reduce((s, r) => s + r.focus.filter(x => !x.ok).length, 0),
    keyIssues: results.reduce((s, r) => s + r.keys.length, 0),
    clipped: results.reduce((s, r) => s + r.clip.length, 0),
    tokenPairs: tc.length, tokenPairsFailed: tc.filter(r => !r.ok).length,
    failures: failures.length,
    infoPages: info.length, infoWarnings: warnings.length,
    pseudoPages: pseudo.length, pseudoClipped: pseudoRows.length, pseudoNew: fresh.length, pseudoKnown: known.size,
  };
  if (!only && !quick) {
    writeFileSync(join(outDir, 'sonuc.json'), JSON.stringify({ summary, failures, pages: results.map(r => ({ screen: r.screen, state: r.state, theme: r.theme, lang: r.lang, controls: r.controls.length, unnamed: r.unnamed.length, axe: r.axe.violations.map(v => v.id), texts: r.px.measured.length, below: r.px.measured.filter(m => !(m.ratio >= m.min)).length, minText: r.px.measured.length ? Math.min(...r.px.measured.map(m => m.ratio)) : null, clip: r.clip.length, keys: r.keys.length, focus: r.focus.length })) }, null, 1));
    writeFileSync(join(outDir, 'ADLAR.md'), names(results, cat));
    writeFileSync(join(outDir, 'OZET.md'), ozet(summary, results, cat, tc, warnings));
  }
  for (const f of failures.slice(0, 200)) console.log(`HATA ${f.where}: ${f.what}${f.detail ? '\n     ' + f.detail.slice(0, 300) : ''}`);
  console.log(JSON.stringify(summary));
  process.exit(failures.length ? 1 : 0);
}

// Erişilebilir adlar: her ekranın normal durumu, TR ve EN yan yana (koyu tema). Sıra = DOM sırası = Tab sırası.
function names(results, cat) {
  const L = ['# Erişilebilir adlar (üretildi)', '', '*`node design/tools/check.mjs` üretir. Her ekranın her durumundaki her etkileşimli öğe denetlenir; burada yalnız **normal** durum, koyu tema, TR ve EN yan yana. Sıra, erişilebilirlik ağacındaki sıradır; bu aynı zamanda Tab ile odak sırasıdır (pozitif tabindex yok).*', ''];
  for (const s of cat) {
    const tr = results.find(r => r.screen === s.id && r.state === 'normal' && r.theme === 'dark' && r.lang === 'tr');
    const en = results.find(r => r.screen === s.id && r.state === 'normal' && r.theme === 'dark' && r.lang === 'en');
    if (!tr) continue;
    L.push(`## ${s.no} · ${s.title[0]} / ${s.title[1]}`, '', `Bölgeler (F6 sırası): ${tr.regions.join(' → ')}`, '', '| # | Rol | TR | EN |', '|---|---|---|---|');
    tr.controls.forEach((c, i) => L.push(`| ${i + 1} | ${c.role} | ${c.name.replace(/\|/g, '\\|')} | ${(en && en.controls[i] ? en.controls[i].name : '').replace(/\|/g, '\\|')} |`));
    L.push('');
  }
  return L.join('\n');
}

function ozet(s, results, cat, tc, warnings) {
  const L = ['# Denetim özeti (üretildi)', '', '*`node design/tools/check.mjs` üretir; CI (`.github/workflows/design.yml`) her `design/**` değişikliğinde koşar. Denetimin kendisi `selftest.mjs` ile sınanır (bilinen bozukluklar kırmızı vermeli).*', ''];
  const nm = s.textsNotMeasured;
  L.push('| Ölçü | Değer |', '|---|---|');
  L.push(`| Denetlenen sayfa (ekran × durum × tema × dil) | ${s.pages} |`, `| Etkileşimli öğe / adsız | ${s.controls} / ${s.unnamed} |`, `| axe ihlali (WCAG 2.2 A/AA) | ${s.axeViolations} |`,
    `| Çizilmiş kontrastı ölçülen yazı / AA altı | ${s.textsMeasured} / ${s.textsBelowAA} |`, `| En düşük oran (normal yazı eşiğine göre) | ${s.textsMinRatioOverNeed} |`,
    `| Ölçülmeyen yazı (neden) | ekran okuyucuya özel ${nm.srOnly || 0}, etkin olmayan (inert, devre dışı) ${nm.inactive || 0}, resmin parçası ${nm.image || 0}, salt emoji ${nm.emoji || 0}, görünmez ${nm.invisible || 0}, açık menünün altında kalan ${nm.covered || 0} |`,
    `| Odak halkası denetlenen / başarısız | ${s.focusRingsChecked} / ${s.focusRingsFailed} |`, `| Klavye yapısı bulgusu | ${s.keyIssues} |`, `| Kırpma ve taşma | ${s.clipped} |`, `| Belirteç çifti / başarısız | ${s.tokenPairs} / ${s.tokenPairsFailed} |`, '');
  L.push('## Ekran başına', '', '| Ekran | Durum | Sayfa | Öğe | Adsız | axe | Yazı | AA altı | En düşük | Kırpma | Klavye |', '|---|---|---|---|---|---|---|---|---|---|---|');
  for (const c of cat) {
    const rs = results.filter(r => r.screen === c.id);
    const m = rs.flatMap(r => r.px.measured);
    L.push(`| ${c.no} ${c.title[0]} | ${c.states.length} | ${rs.length} | ${rs.reduce((x, r) => x + r.controls.length, 0)} | ${rs.reduce((x, r) => x + r.unnamed.length, 0)} | ${rs.reduce((x, r) => x + r.axe.violations.length, 0)} | ${m.length} | ${m.filter(x => !(x.ratio >= x.min)).length} | ${m.length ? Math.min(...m.map(x => x.ratio)).toFixed(2) : '—'} | ${rs.reduce((x, r) => x + r.clip.length, 0)} | ${rs.reduce((x, r) => x + r.keys.length, 0)} |`);
  }
  L.push('', '## En düşük belirteç kontrastları', '', '| Tema | Tür | Ön | Zemin | Oran | En az |', '|---|---|---|---|---|---|');
  for (const r of tc.slice().sort((a, b) => a.ratio / a.min - b.ratio / b.min).slice(0, 12)) L.push(`| ${r.theme} | ${r.kind} | ${r.fg} | ${r.bg} | ${r.ratio.toFixed(2)} | ${r.min} |`);
  L.push('', '## Bilgi: büyük yazı (%125) ve sıkı yoğunluk', '', `*Her ekranın normal durumu, koyu tema, TR; ${s.infoPages} sayfa. Bu iki kip kırmızı yapmaz; bulunanlar aşağıda.*`, '');
  if (!warnings.length) L.push('Bulgu yok.'); else for (const w of warnings) L.push(`- ${w}`);
  return L.join('\n') + '\n';
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) main().catch(e => { console.error(e); process.exit(2); });
