// Tasarım denetimi (k4asqg). Görünmez Chromium; pencere açmaz.
//  1. tokens.css, tokens/tokens.json ile aynı mı (üretim güncel mi)
//  2. belirteç çiftlerinin kontrastı (WCAG 2.2 AA; tokens/tokens.json contrastPairs)
//  3. her ekran × durum × tema × dil için:
//     a. axe-core: color-contrast ve ad kuralları (wcag2a/aa, wcag21a/aa, wcag22aa)
//     b. erişilebilirlik ağacı: etkileşimli her düğümün boş olmayan adı var
//     c. kırpma: eylem adı (düğme, sekme, durum, etiket) asla kesilmez; kullanıcı verisi yalnız "…" ile kesilir
// Çıktı: design/denetim/sonuc.json, design/denetim/OZET.md, design/denetim/ADLAR.md. Hata varsa çıkış 1.
// Kullanım: node check.mjs [--screen a,b] [--quick]   (--quick: yalnız koyu+TR ve açık+EN)
import { chromium } from 'playwright';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { createRequire } from 'node:module';
import { catalogue, open, url } from './shoot.mjs';
import { tokenContrast } from './token-contrast.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const design = join(here, '..');
const require = createRequire(import.meta.url);
const axeSource = readFileSync(require.resolve('axe-core/axe.min.js'), 'utf8');
const arg = n => { const i = process.argv.indexOf('--' + n); return i > 0 ? process.argv[i + 1] : undefined; };
const quick = process.argv.includes('--quick');
const INTERACTIVE = new Set(['button', 'link', 'textbox', 'searchbox', 'checkbox', 'radio', 'switch', 'tab', 'menuitem', 'menuitemcheckbox', 'menuitemradio', 'option', 'combobox', 'slider', 'spinbutton', 'treeitem', 'listbox', 'gridcell']);

// c. kırpma denetimi (sayfada çalışır)
function clipCheck() {
  const ACTION = '.btn, .tab, .htab, .nav, .chip, .st, .tag, .kbd, .risk, .pick, .seg > *, .menu .it, .label, h1, h2, h3, .badge';
  const out = [];
  for (const el of document.querySelectorAll('body *')) {
    if (!el.childNodes.length) continue;
    const hasText = [...el.childNodes].some(n => n.nodeType === 3 && n.textContent.trim());
    if (!hasText || el.closest('.sr-only')) continue;
    const cs = getComputedStyle(el);
    if (cs.display === 'none' || cs.visibility === 'hidden') continue;
    const r = el.getBoundingClientRect();
    if (!r.width || !r.height) continue;
    const over = el.scrollWidth > el.clientWidth + 1 && cs.overflowX !== 'visible';
    const inAction = el.closest(ACTION);
    const ellipsis = cs.textOverflow === 'ellipsis';
    let bad = null;
    if (over && !ellipsis) bad = 'kesik (… yok)';
    else if (over && ellipsis && inAction && !el.classList.contains('ell') && !el.closest('.ell')) bad = 'eylem adı kesildi';
    // eylem öğesinin kutusu, kendi kabından taşıyor mu (ör. düğme kartın dışına)?
    if (!bad && inAction === el && el.parentElement) {
      const pr = el.parentElement.getBoundingClientRect();
      const pcs = getComputedStyle(el.parentElement);
      if (pcs.overflowX !== 'visible' && (r.right > pr.right + 1 || r.left < pr.left - 1) && r.width < 600) bad = 'kabından taşıyor';
    }
    if (bad) out.push({ why: bad, text: el.textContent.trim().slice(0, 60), cls: el.className && el.className.baseVal === undefined ? String(el.className).slice(0, 40) : el.tagName });
  }
  // denetim, kesen en yakın kabın sağ kenarını (ya da pencereyi) geçiyor mu? (kısmen ya da tamamen görünmez olur)
  const CTRL = 'button, a[href], input, select, textarea, [role="button"], [role="tab"], [role="switch"], [role="checkbox"], [role="radio"], [role="option"], [role="menuitem"], [role="textbox"]';
  for (const el of document.querySelectorAll(CTRL)) {
    if (el.closest('[aria-hidden="true"], .sr-only')) continue;
    const r = el.getBoundingClientRect();
    if (!r.width || !r.height) continue;
    let right = window.innerWidth, bottomClip = null;
    for (let a = el.parentElement; a; a = a.parentElement) {
      const cs = getComputedStyle(a);
      if (cs.overflowX !== 'visible') { right = Math.min(right, a.getBoundingClientRect().right); break; }
    }
    if (r.right > right + 1) out.push({ why: 'denetim kabının sağ kenarını geçiyor', text: (el.textContent.trim() || el.getAttribute('aria-label') || '').slice(0, 60), cls: String(el.className).slice(0, 40) });
  }
  return out;
}

// axe "incomplete" düğümleri için kontrast: zemin, atalardan saydamlık karıştırılarak bulunur;
// degrade zeminlerde her durak ayrı ölçülür ve en kötüsü alınır. Sözde öğeler (ince süs çizgileri) yok sayılır.
function measure(targets) {
  const parse = s => {
    let m = s.match(/rgba?\(([^)]+)\)/);
    if (m) { const v = m[1].split(/[ ,/]+/).filter(Boolean).map(Number); return { r: v[0], g: v[1], b: v[2], a: v[3] === undefined ? 1 : v[3] }; }
    m = s.match(/color\(srgb ([^)]+)\)/);
    if (m) { const v = m[1].split(/[ /]+/).filter(Boolean).map(Number); return { r: v[0] * 255, g: v[1] * 255, b: v[2] * 255, a: v[3] === undefined ? 1 : v[3] }; }
    return null;
  };
  const over = (t, b) => ({ r: t.r * t.a + b.r * (1 - t.a), g: t.g * t.a + b.g * (1 - t.a), b: t.b * t.a + b.b * (1 - t.a), a: 1 });
  const lin = c => { c /= 255; return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4); };
  const lum = c => 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b);
  const ratio = (f, b) => { const x = lum(f), y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
  const out = [];
  for (const sel of targets) {
    let el; try { el = document.querySelector(sel); } catch { continue; }
    if (!el) continue;
    const cs = getComputedStyle(el);
    // zemin katmanları: en dıştan içe
    const chain = [];
    for (let e = el; e; e = e.parentElement) chain.push(e);
    let bgs = [{ r: 0, g: 0, b: 0, a: 1 }];
    const root = getComputedStyle(document.body).backgroundColor;
    bgs = [over(parse(root) || { r: 0, g: 0, b: 0, a: 1 }, { r: 255, g: 255, b: 255, a: 1 })];
    let opacity = 1;
    for (const e of chain.reverse()) {
      const s = getComputedStyle(e);
      opacity *= Number(s.opacity);
      const bc = parse(s.backgroundColor);
      if (bc && bc.a > 0) bgs = bgs.map(b => over(bc, b));
      if (s.backgroundImage && s.backgroundImage !== 'none') {
        const stops = [...s.backgroundImage.matchAll(/(rgba?\([^)]+\)|color\(srgb [^)]+\))/g)].map(m => parse(m[1])).filter(Boolean);
        if (stops.length) bgs = bgs.flatMap(b => stops.map(st => over(st, b)));
      }
    }
    let fg = parse(cs.color); if (!fg) continue;
    fg = { ...fg, a: fg.a * opacity };
    const worst = Math.min(...bgs.map(b => ratio(fg.a < 1 ? over(fg, b) : fg, b)));
    const px = parseFloat(cs.fontSize), bold = Number(cs.fontWeight) >= 700;
    const min = px >= 24 || (bold && px >= 18.66) ? 3 : 4.5;
    out.push({ sel, ratio: Math.round(worst * 100) / 100, min, fgRaw: cs.color, bgRaw: chain.map(e => getComputedStyle(e).backgroundColor + ' ' + getComputedStyle(e).backgroundImage).filter(x => !/rgba\(0, 0, 0, 0\) none/.test(x)).join(' | ').slice(0, 300), text: el.textContent.trim().slice(0, 40), hidden: !!el.closest('[aria-hidden="true"]') });
  }
  return out;
}

async function auditPage(page, cdp) {
  await page.addScriptTag({ content: axeSource });
  const axe = await page.evaluate(async () => {
    const r = await window.axe.run(document, {
      runOnly: { type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'] },
      resultTypes: ['violations', 'incomplete'],
    });
    const pick = v => ({ id: v.id, impact: v.impact, help: v.help, nodes: v.nodes.slice(0, 6).map(n => ({ target: n.target.join(' '), summary: (n.failureSummary || '').split('\n').slice(0, 3).join(' ') })), count: v.nodes.length });
    const inc = r.incomplete.filter(v => v.id === 'color-contrast');
    return { violations: r.violations.map(pick), incomplete: inc.map(pick), incTargets: inc.flatMap(v => v.nodes.map(n => n.target[0])) };
  });
  // axe'in ölçemediği düğümler (sözde öğe, degrade zemin): kendi ölçümümüz
  const own = await page.evaluate(measure, axe.incTargets);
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
  const regions = await page.evaluate(() => [...document.querySelectorAll('[data-region]')].map(e => `${e.dataset.region}:${e.getAttribute('aria-label') || e.tagName}`));
  return { axe, controls, unnamed, clip, regions, own };
}

async function main() {
  const failures = [];
  // 1-2. belirteçler
  try { execFileSync(process.execPath, [join(here, 'tokens.mjs'), '--check'], { stdio: 'pipe' }); } catch (e) { failures.push({ where: 'tokens', what: 'tokens.css güncel değil' }); }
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
    for (const state of s.states) for (const theme of ['dark', 'light']) for (const lang of ['tr', 'en']) {
      if (quick && !((theme === 'dark' && lang === 'tr') || (theme === 'light' && lang === 'en'))) continue;
      jobs.push({ screen: s.id, no: s.no, title: s.title, state, theme, lang });
    }
    // renk varyantı B (sıcak grafit): her ekranın normal durumu da denetlenir
    if (!quick) jobs.push({ screen: s.id, no: s.no, title: s.title, state: 'normal', theme: 'dark-warm', lang: 'tr' });
    // bilgi amaçlı (kırmızı yapmaz, OZET.md'de sayılır): büyük yazı (%125) ve sıkı yoğunluk, normal durum, koyu, TR
    if (!quick) for (const extra of ['scale=125', 'density=compact']) jobs.push({ screen: s.id, no: s.no, title: s.title, state: 'normal', theme: 'dark', lang: 'tr', extra, info: true });
  }
  const results = [];
  const W = 4;
  let i = 0;
  await Promise.all(Array.from({ length: W }, async () => {
    const page = await open(browser);
    const cdp = await page.context().newCDPSession(page);
    while (i < jobs.length) {
      const j = jobs[i++];
      await page.goto(url(`screen=${j.screen}&state=${j.state}&theme=${j.theme}&lang=${j.lang}${j.extra ? '&' + j.extra : ''}`));
      await page.waitForSelector('body[data-ready="1"]');
      const r = await auditPage(page, cdp);
      results.push({ ...j, ...r });
    }
    await page.close();
  }));
  await browser.close();
  results.sort((a, b) => (a.no + a.screen + a.state + a.theme + a.lang).localeCompare(b.no + b.screen + b.state + b.theme + b.lang));

  const info = results.filter(r => r.info);
  const warnings = info.flatMap(r => [...r.clip.map(c => `${r.screen}/${r.extra}: kırpma: ${c.why}: "${c.text}"`), ...r.unnamed.map(u => `${r.screen}/${r.extra}: adsız ${u.role}`), ...r.axe.violations.map(v => `${r.screen}/${r.extra}: axe ${v.id} ×${v.count}`)]);
  results.splice(0, results.length, ...results.filter(r => !r.info));
  for (const r of results) {
    const where = `${r.screen}/${r.state}/${r.theme}/${r.lang}`;
    for (const v of r.axe.violations) failures.push({ where, what: `axe ${v.id} ×${v.count}: ${v.nodes.map(n => n.target).join(' | ')}`, detail: v.nodes.map(n => n.summary).join(' / ') });
    for (const u of r.unnamed) failures.push({ where, what: `adsız ${u.role}` });
    for (const m of r.own) if (!(m.ratio >= m.min)) failures.push({ where, what: `kontrast (kendi ölçüm) ${m.ratio} < ${m.min}: "${m.text}" ${m.sel}`, detail: `ön ${m.fgRaw}; zemin ${m.bgRaw}` });
    for (const c of r.clip) failures.push({ where, what: `kırpma: ${c.why}: "${c.text}" (${c.cls})` });
  }

  const outDir = join(design, 'denetim');
  mkdirSync(outDir, { recursive: true });
  const summary = {
    pages: results.length,
    controls: results.reduce((s, r) => s + r.controls.length, 0),
    unnamed: results.reduce((s, r) => s + r.unnamed.length, 0),
    axeViolations: results.reduce((s, r) => s + r.axe.violations.reduce((x, v) => x + v.count, 0), 0),
    contrastIncomplete: results.reduce((s, r) => s + r.axe.incomplete.reduce((x, v) => x + v.count, 0), 0),
    contrastOwnMeasured: results.reduce((s, r) => s + r.own.length, 0),
    contrastOwnMin: (v => (isFinite(v) ? v.toFixed(2) : '—'))(Math.min(...results.flatMap(r => r.own.map(m => m.ratio / m.min * 4.5)))),
    contrastOwnFailed: results.reduce((s, r) => s + r.own.filter(m => !(m.ratio >= m.min)).length, 0),
    clipped: results.reduce((s, r) => s + r.clip.length, 0),
    tokenPairs: tc.length, tokenPairsFailed: tc.filter(r => !r.ok).length,
    failures: failures.length,
    infoPages: info.length, infoWarnings: warnings.length,
  };
  if (!only && !quick) {
    writeFileSync(join(outDir, 'sonuc.json'), JSON.stringify({ summary, failures, pages: results.map(r => ({ screen: r.screen, state: r.state, theme: r.theme, lang: r.lang, controls: r.controls.length, unnamed: r.unnamed.length, axe: r.axe.violations.map(v => v.id), incomplete: r.axe.incomplete.reduce((x, v) => x + v.count, 0), clip: r.clip.length })) }, null, 1));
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
  const L = ['# Denetim özeti (üretildi)', '', '*`node design/tools/check.mjs` üretir; CI (`.github/workflows/design.yml`) her `design/**` değişikliğinde koşar.*', ''];
  L.push('| Ölçü | Değer |', '|---|---|');
  L.push(`| Denetlenen sayfa (ekran × durum × tema × dil) | ${s.pages} |`, `| Etkileşimli öğe | ${s.controls} |`, `| Adsız etkileşimli öğe | ${s.unnamed} |`, `| axe ihlali (WCAG 2.2 A/AA) | ${s.axeViolations} |`, `| Kontrastı axe'in ölçemediği düğüm (incomplete) | ${s.contrastIncomplete} |`, `| Bunlardan kendi ölçümümüzle ölçülen / AA altı | ${s.contrastOwnMeasured} / ${s.contrastOwnFailed} |`, `| Kırpılan metin | ${s.clipped} |`, `| Belirteç çifti / başarısız | ${s.tokenPairs} / ${s.tokenPairsFailed} |`, '');
  L.push('## Ekran başına', '', '| Ekran | Durum sayısı | Sayfa | Öğe | Adsız | axe | Kırpma |', '|---|---|---|---|---|---|---|');
  for (const c of cat) {
    const rs = results.filter(r => r.screen === c.id);
    L.push(`| ${c.no} ${c.title[0]} | ${c.states.length} | ${rs.length} | ${rs.reduce((x, r) => x + r.controls.length, 0)} | ${rs.reduce((x, r) => x + r.unnamed.length, 0)} | ${rs.reduce((x, r) => x + r.axe.violations.length, 0)} | ${rs.reduce((x, r) => x + r.clip.length, 0)} |`);
  }
  L.push('', '## En düşük belirteç kontrastları', '', '| Tema | Tür | Ön | Zemin | Oran | En az |', '|---|---|---|---|---|---|');
  for (const r of tc.slice().sort((a, b) => a.ratio / a.min - b.ratio / b.min).slice(0, 12)) L.push(`| ${r.theme} | ${r.kind} | ${r.fg} | ${r.bg} | ${r.ratio.toFixed(2)} | ${r.min} |`);
  L.push('', '## Bilgi: büyük yazı (%125) ve sıkı yoğunluk', '', `*Her ekranın normal durumu, koyu tema, TR; ${s.infoPages} sayfa. Bu iki kip kırmızı yapmaz; bulunanlar aşağıda.*`, '');
  if (!warnings.length) L.push('Bulgu yok.'); else for (const w of warnings) L.push(`- ${w}`);
  return L.join('\n') + '\n';
}

main().catch(e => { console.error(e); process.exit(2); });
