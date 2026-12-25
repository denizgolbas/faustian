// Bileşen tanımının (catalogue/components.json) kural denetimi: test_id, rol, ad, durumlar, ekran okuyucu bulguları.
// Kural metni: design/components.md. Hata varsa çıkış 1. check.mjs ve selftest.mjs de bu işlevi çağırır.
// Kullanım: node lint-components.mjs [components.json]
import { readFileSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
export const STATES = ['default', 'hover', 'pressed', 'focused', 'disabled', 'error'];
const KEBAB = /^[a-z][a-z0-9]*(-[a-z0-9]+)*$/;
// WAI-ARIA rolleri (bileşenin kök öğesi); "text" ve "none" ARIA rolü değil: metin düğümü ve süs.
const ROLES = new Set(['button', 'checkbox', 'radio', 'radiogroup', 'switch', 'tab', 'textbox', 'option', 'menuitem', 'group', 'status', 'alert', 'meter', 'progressbar', 'text', 'none', 'heading', 'listitem']);
// Durağan metin taşıyan roller: GPUI/AccessKit'te metin `aria_value` ile verilir (zna5th RAPOR.md › "İlk koşuda bulunan hata":
// Windows'ta `aria_label` ile verilen durum etiketi adsız çıktı).
const STATIC_TEXT = new Set(['text', 'status', 'alert']);

export function lintComponents(doc) {
  const f = [];
  const add = (id, kind, what) => f.push({ where: `components/${id}`, kind, what });
  const seen = new Set();
  if (!doc || !Array.isArray(doc.components)) return [{ where: 'components', kind: 'test_id', what: 'components dizisi yok' }];
  if (JSON.stringify(doc.states) !== JSON.stringify(STATES)) f.push({ where: 'components', kind: 'durum', what: `states ${STATES.join(', ')} olmalı` });
  const groups = Object.keys(doc.groups || {});
  for (const c of doc.components) {
    const id = c.id || '(adsız)';
    if (!c.id || !KEBAB.test(c.id)) add(id, 'test_id', `id kebab-case olmalı: "${c.id}"`);
    if (seen.has(c.id)) add(id, 'test_id', 'id iki kez var');
    seen.add(c.id);
    // test_id kuralı: her bileşenin kalıcı bir test_id parçası var (örnekte <kapsam>.<parça>.<ad>)
    if (!c.testId) add(id, 'test_id', 'test_id yok: her bileşenin test_id parçası olmalı');
    else if (!KEBAB.test(c.testId)) add(id, 'test_id', `test_id kebab-case olmalı: "${c.testId}"`);
    else if (c.testId !== c.id) add(id, 'test_id', `test_id ("${c.testId}") bileşen id'siyle ("${c.id}") aynı olmalı`);
    if (!ROLES.has(c.role)) add(id, 'rol', `rol bilinmiyor: "${c.role}"`);
    if (!groups.includes(c.group)) add(id, 'rol', `grup yok: "${c.group}"`);
    if (!c.gpui || !c.gpui.role) add(id, 'rol', 'gpui.role (AccessKit rolü) yok');
    if (!c.gpui || !['label', 'value', 'none'].includes(c.gpui.text)) add(id, 'rol', 'gpui.text label | value | none olmalı');
    else if (STATIC_TEXT.has(c.role) && c.gpui.text !== 'value') add(id, 'rol', `durağan metin (${c.role}) aria_value ile verilmeli, aria_label ile değil (zna5th: Windows'ta adsız çıktı)`);
    if (['heading', 'listitem'].includes(c.role) && !/zna5th/.test(c.quirk || '')) add(id, 'rol', `${c.role} rolünün platform tuhaflığı (zna5th) quirk alanında yazılmalı`);
    if (c.interactive) {
      if (!['text', 'aria-label', 'label'].includes(c.name)) add(id, 'rol', 'etkileşimli bileşenin adı olmalı: name text | aria-label | label');
      if (c.na && Object.keys(c.na).length) add(id, 'durum', `etkileşimli bileşende "na" olamaz: ${Object.keys(c.na).join(', ')}`);
    }
    for (const [s, why] of Object.entries(c.na || {})) {
      if (!STATES.includes(s)) add(id, 'durum', `na: bilinmeyen durum "${s}"`);
      else if (s === 'default') add(id, 'durum', 'varsayılan durum "na" olamaz');
      if (!String(why || '').trim()) add(id, 'durum', `na.${s} gerekçesiz`);
    }
  }
  return f;
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const path = process.argv[2] || join(here, '..', 'catalogue', 'components.json');
  const doc = JSON.parse(readFileSync(path, 'utf8'));
  const f = lintComponents(doc);
  for (const x of f) console.log(`HATA ${x.where}: ${x.what}`);
  console.log(`${doc.components.length} bileşen, ${f.length} hata`);
  process.exit(f.length ? 1 : 0);
}
