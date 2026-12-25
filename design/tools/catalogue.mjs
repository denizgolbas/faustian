// Bileşen kataloğunun denetimi (0mf43w). Katalog sayfası (view.html?screen=katalog&state=<grup>) üzerinde:
//  1. forceStates: üzerinde, basılı ve odak durumları CDP ile gerçek CSS durumu olarak zorlanır (data-force)
//  2. catalogueAudit:
//     - eksik durum: tanımda "na" gerekçesi olmayan her durumun çizimi olmalı; "na" denen durum çizilmemeli
//     - durumlar birbirinden ayırt edilir: üzerinde, basılı, odak, devre dışı ve hata çizimi varsayılandan, basılı da üzerindekinden
//       (hesaplanmış stil) farklı olmalı; yani CSS'te o durumun kuralı silinirse kırmızı
//     - devre dışı: aria-disabled ya da disabled; hata: ikon + yazı (açıklama öğesi aria-describedby ile bağlı), yalnız renk değil
//     - odak halkası: odak zorlanmış ve zorlanmamış çekim karşılaştırılır; ≥ 3:1 ve çevrenin yarısından fazlası
//     - rol ve ad: erişilebilirlik ağacındaki rol tanımdakiyle aynı, adı gereken bileşenin adı boş değil
//     - test_id: her örnek ve her etkileşimli öğe data-test-id taşır, deseni tutar, sayfada tektir
// Yazı kontrastı, axe, kırpma gibi öteki denetimler check.mjs'te aynı sayfada, her durum için koşar.
import { PNG } from 'pngjs';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { DSF, GLYPH, diffAt, ratioAt } from './pixels.mjs';

const here = dirname(fileURLToPath(import.meta.url));
export const STATES = ['default', 'hover', 'pressed', 'focused', 'disabled', 'error'];
export function loadComponents(path = process.env.FAUSTIAN_COMPONENTS_JSON || join(here, '..', 'catalogue', 'components.json')) {
  return JSON.parse(readFileSync(path, 'utf8'));
}

/** [data-force] taşıyan her öğede CDP ile sözde sınıfları zorla. */
export async function forceStates(page, cdp) {
  await cdp.send('DOM.enable'); await cdp.send('CSS.enable');
  const { root } = await cdp.send('DOM.getDocument', { depth: 0 });
  const { nodeIds } = await cdp.send('DOM.querySelectorAll', { nodeId: root.nodeId, selector: '[data-force]' });
  for (const nodeId of nodeIds) {
    const { attributes } = await cdp.send('DOM.getAttributes', { nodeId });
    const v = attributes[attributes.indexOf('data-force') + 1];
    await cdp.send('CSS.forcePseudoState', { nodeId, forcedPseudoClasses: v.split(' ') });
  }
  await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
  return nodeIds.length;
}

/** Sayfada çalışır: her hücrenin imzasını ve işaretlerini okur. */
export function probeCells(group) {
  const PROPS = ['color', 'backgroundColor', 'borderTopColor', 'borderRightColor', 'borderBottomColor', 'borderLeftColor', 'borderTopWidth', 'boxShadow', 'outlineStyle', 'outlineColor', 'outlineWidth', 'textDecorationLine', 'opacity'];
  const style = el => PROPS.map(p => getComputedStyle(el)[p]).join('|') + '|' + getComputedStyle(el, '::after').backgroundColor + '|' + getComputedStyle(el, '::after').left;
  const visibleText = el => [...el.querySelectorAll('*')].filter(e => !e.closest('.sr-only')).map(e => [...e.childNodes].filter(n => n.nodeType === 3).map(n => n.textContent.trim()).join('')).join(' ').replace(/\s+/g, ' ').trim();
  const out = [];
  for (const td of document.querySelectorAll('td.cat-cell')) {
    const els = [td, ...td.querySelectorAll('*')].slice(0, 60);
    const roots = [...td.querySelectorAll('[data-test-id]')];
    const root = roots[0] || null;
    const described = root && (root.getAttribute('aria-describedby') || '');
    const descEl = described ? document.getElementById(described.split(' ')[0]) : null;
    out.push({
      id: td.dataset.component, state: td.dataset.state, group,
      testId: root ? root.getAttribute('data-test-id') : null,
      hasRoot: !!root,
      naMark: !!td.querySelector('[data-na]'),
      style: els.map(style).join('\n'),
      text: visibleText(td),
      disabled: !!(root && (root.getAttribute('aria-disabled') === 'true' || root.disabled || root.closest('[aria-disabled="true"]') || td.querySelector('[aria-disabled="true"], :disabled'))),
      errorCue: {
        described: !!descEl, describedText: descEl ? descEl.textContent.trim() : '',
        icon: !!(descEl && descEl.querySelector('.ic')) || !!td.querySelector('.ic-alert'),
        cls: !!td.querySelector('.err, [role="alert"]'),
      },
      hasForce: !!td.querySelector('[data-force]'),
    });
  }
  // test_id: etkileşimli her öğe taşımalı; hepsi desene uymalı ve sayfada tek olmalı
  const INTERACTIVE_ROLES = new Set(['button', 'checkbox', 'radio', 'switch', 'tab', 'menuitem', 'menuitemcheckbox', 'menuitemradio', 'option', 'textbox', 'combobox', 'slider', 'spinbutton', 'searchbox', 'link', 'treeitem']);
  const interactive = [...document.querySelectorAll('.cat button, .cat input, .cat select, .cat textarea, .cat a[href], .cat [role]')].filter(e => {
    const r = e.getAttribute('role');
    return /^(BUTTON|INPUT|SELECT|TEXTAREA)$/.test(e.tagName) || e.matches('a[href]') || INTERACTIVE_ROLES.has(r);
  });
  const missing = interactive.filter(e => !e.getAttribute('data-test-id')).map(e => `${e.tagName.toLowerCase()}${e.getAttribute('role') ? '[' + e.getAttribute('role') + ']' : ''} "${(e.getAttribute('aria-label') || e.textContent || '').trim().slice(0, 30)}"`);
  const ids = [...document.querySelectorAll('.cat [data-test-id]')].map(e => e.getAttribute('data-test-id'));
  const dup = ids.filter((x, i) => ids.indexOf(x) !== i);
  return { cells: out, missing, ids, dup };
}

/** Odak halkası: zorlanmış ve zorlanmamış çekim; ≥ 3:1 ve çevrenin yarısı. */
async function focusRings(page, cdp, cells) {
  const res = [];
  await cdp.send('DOM.enable');
  const { root } = await cdp.send('DOM.getDocument', { depth: 0 });
  const frame = () => page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
  await page.screenshot({ animations: 'disabled', caret: 'hide', clip: { x: 0, y: 0, width: 8, height: 8 } }); // ilk çekim ısınma
  for (const c of [cells[0], ...cells].filter(Boolean).map((x, i) => ({ ...x, warm: i === 0 }))) {
    const sel = `td.cat-cell[data-component="${c.id}"][data-state="focused"] [data-force]`;
    const { nodeId } = await cdp.send('DOM.querySelector', { nodeId: root.nodeId, selector: sel });
    if (!nodeId) continue;
    const box = await page.evaluate(s => { const e = document.querySelector(s); const r = e.getBoundingClientRect(); return { x: r.left, y: r.top, w: r.width, h: r.height }; }, sel);
    const clip = { x: Math.max(0, Math.floor(box.x - 6)), y: Math.max(0, Math.floor(box.y - 6)), width: Math.ceil(box.w + 12), height: Math.ceil(box.h + 12) };
    const { attributes } = await cdp.send('DOM.getAttributes', { nodeId });
    const force = attributes[attributes.indexOf('data-force') + 1].split(' ');
    await cdp.send('CSS.forcePseudoState', { nodeId, forcedPseudoClasses: [] });
    await frame();
    const before = PNG.sync.read(await page.screenshot({ clip, animations: 'disabled', caret: 'hide' }));
    await cdp.send('CSS.forcePseudoState', { nodeId, forcedPseudoClasses: force });
    await frame();
    const after = PNG.sync.read(await page.screenshot({ clip, animations: 'disabled', caret: 'hide' }));
    const vals = [];
    for (let i = 0; i < before.data.length; i += 4) if (diffAt(before.data, after.data, i) >= GLYPH) vals.push(ratioAt(before.data, after.data, i));
    vals.sort((p, q) => q - p);
    const perim = (box.w + box.h) * DSF; // 2·(w+h)·DSF / 2
    const r = vals.length ? vals[Math.floor(vals.length * 0.2)] : 1;
    if (c.warm) continue; // ilk yineleme ısınma: ilk çekimde CDP durumu henüz işlenmemiş oluyor
    res.push({ id: c.id, changed: vals.length, need: Math.round(perim), ratio: Math.round(r * 100) / 100, ok: vals.length >= perim && r >= 3 });
  }
  return res;
}

/** Rol ve ad: her hücrenin kök öğesinin erişilebilirlik düğümü. */
async function roles(cdp, cells) {
  const res = [];
  await cdp.send('DOM.enable'); await cdp.send('Accessibility.enable');
  const { root } = await cdp.send('DOM.getDocument', { depth: 0 });
  for (const c of cells) {
    if (!c.testId) continue;
    const { nodeId } = await cdp.send('DOM.querySelector', { nodeId: root.nodeId, selector: `[data-test-id="${c.testId}"]` });
    if (!nodeId) continue;
    const { node } = await cdp.send('DOM.describeNode', { nodeId });
    const { nodes } = await cdp.send('Accessibility.getPartialAXTree', { backendNodeId: node.backendNodeId, fetchRelatives: false });
    const ax = nodes[0] || {};
    res.push({ id: c.id, state: c.state, role: ax.role && ax.role.value, name: ((ax.name && ax.name.value) || '').trim(), ignored: !!ax.ignored });
  }
  return res;
}

// Chromium'un erişilebilirlik rolü adı → tanımdaki rol (bir ARIA rolünün ağaçta farklı görünebildiği yerler)
const AX_ALIAS = { menuitem: ['menuitem', 'option'], none: ['none', 'generic', 'presentation', 'ignored', 'StaticText', 'LineBreak'], text: ['StaticText', 'generic', 'text', 'none'], group: ['group'], status: ['status', 'alert'] };

/** Sayfada (grup) her bileşen × durum için denetim. Hata satırları: {where, kind, what}. */
export async function catalogueAudit(page, cdp, group, doc = loadComponents()) {
  const comps = doc.components.filter(c => c.group === group);
  const probe = await page.evaluate(probeCells, group);
  const f = [];
  const w = (id, st) => `${group}/${id}/${st}`;
  const cell = (id, st) => probe.cells.find(c => c.id === id && c.state === st);
  const sig = (id, st) => { const c = cell(id, st); return c ? c.style : null; };
  for (const c of comps) {
    for (const st of STATES) {
      const x = cell(c.id, st);
      const naWhy = c.na && c.na[st];
      if (!x) { f.push({ where: w(c.id, st), kind: 'durum', what: `katalogda hücre yok: ${c.id} / ${st}` }); continue; }
      if (!x.hasRoot && !naWhy) f.push({ where: w(c.id, st), kind: 'durum', what: `eksik durum: ${c.id} bileşeninin "${st}" durumu çizilmemiş ve tanımda "na" gerekçesi yok` });
      if (x.hasRoot && naWhy) f.push({ where: w(c.id, st), kind: 'durum', what: `${c.id} / ${st} tanımda "na" ama çizilmiş` });
      if (!x.hasRoot && naWhy && !x.naMark) f.push({ where: w(c.id, st), kind: 'durum', what: `${c.id} / ${st}: "na" görünür biçimde yazılmamış` });
      if (!x.hasRoot) continue;
      if (x.testId !== `katalog.${c.testId}.${st}`) f.push({ where: w(c.id, st), kind: 'test_id', what: `test_id "${x.testId}" olmalı "katalog.${c.testId}.${st}"` });
      const def = sig(c.id, 'default');
      if (['hover', 'pressed', 'focused'].includes(st)) {
        if (!x.hasForce) f.push({ where: w(c.id, st), kind: 'durum', what: `${st} durumu zorlanmamış (data-force yok)` });
        if (def && x.style === def) f.push({ where: w(c.id, st), kind: 'durum', what: `${c.id}: "${st}" varsayılandan farklı çizilmiyor (CSS'te ${st} kuralı yok)` });
      }
      if (st === 'pressed' && cell(c.id, 'hover') && x.style === sig(c.id, 'hover')) f.push({ where: w(c.id, st), kind: 'durum', what: `${c.id}: "pressed" "hover"dan ayırt edilemiyor (:active kuralı yok)` });
      if (st === 'disabled') {
        if (!x.disabled) f.push({ where: w(c.id, st), kind: 'durum', what: `${c.id}: devre dışı çizimde aria-disabled/disabled yok` });
        if (def && x.style === def) f.push({ where: w(c.id, st), kind: 'durum', what: `${c.id}: devre dışı varsayılandan farklı görünmüyor` });
      }
      if (st === 'error') {
        const e = x.errorCue;
        if (c.interactive) {
          if (!e.described || !e.describedText) f.push({ where: w(c.id, st), kind: 'durum', what: `${c.id}: hata, aria-describedby ile bağlı bir açıklama yazısı taşımıyor` });
          else if (!e.icon) f.push({ where: w(c.id, st), kind: 'durum', what: `${c.id}: hata yalnız renkten ibaret; ikon yok` });
        } else if (!e.cls) f.push({ where: w(c.id, st), kind: 'durum', what: `${c.id}: hata çiziminde .err sınıfı ya da role=alert yok` });
        if (def && x.style === def && x.text === cell(c.id, 'default').text) f.push({ where: w(c.id, st), kind: 'durum', what: `${c.id}: hata varsayılandan farklı görünmüyor` });
      }
    }
  }
  // test_id
  for (const m of probe.missing) f.push({ where: group, kind: 'test_id', what: `test_id yok: ${m}` });
  for (const d of new Set(probe.dup)) f.push({ where: group, kind: 'test_id', what: `test_id sayfada tek değil: ${d}` });
  const re = new RegExp(doc.testIdPattern);
  for (const id of probe.ids) if (!re.test(id)) f.push({ where: group, kind: 'test_id', what: `test_id desene uymuyor: "${id}" (<kapsam>.<bileşen>.<ad>, kebab-case)` });
  // rol ve ad
  const R = await roles(cdp, probe.cells.filter(c => c.hasRoot));
  for (const r of R) {
    const c = comps.find(x => x.id === r.id);
    const want = AX_ALIAS[c.role] || [c.role];
    if (!want.includes(r.role)) f.push({ where: w(r.id, r.state), kind: 'rol', what: `${c.id}: erişilebilirlik ağacında rol "${r.role}", tanımda "${c.role}"` });
    if (c.name !== 'none' && !r.name) f.push({ where: w(r.id, r.state), kind: 'rol', what: `${c.id}: adı olması gereken bileşen adsız (${c.name})` });
  }
  // odak halkası
  const fr = await focusRings(page, cdp, probe.cells.filter(c => c.state === 'focused' && c.hasRoot && comps.find(x => x.id === c.id && x.interactive)));
  for (const x of fr) if (!x.ok) f.push({ where: w(x.id, 'focused'), kind: 'odak', what: `odak halkası: oran ${x.ratio} (≥ 3), değişen piksel ${x.changed}/${x.need}` });
  return { failures: f, cells: probe.cells.length, roles: R.length, rings: fr.length };
}
