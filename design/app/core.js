/* Faustian v3 tasarım maketi · çekirdek.
   Her ekran tek bir view.html'den çizilir: ?screen=<id>&state=<durum>&theme=dark|light&lang=tr|en|pseudo
   Ek: &density=compact · &scale=125 (büyük yazı) · &rail=left|right|hidden|mini · &notes=off · &variant=a|b
   Kural: ekran dosyaları ham renk yazmaz; her etkileşimli öğenin erişilebilir adı vardır (tools/check.mjs denetler). */
(function () {
  const q = new URLSearchParams(location.search);
  const P = {
    screen: q.get('screen') || 'ajanlar',
    state: q.get('state') || 'normal',
    theme: q.get('theme') || 'dark',
    lang: q.get('lang') || 'tr',
    density: q.get('density') || 'comfortable',
    scale: q.get('scale') || '100',
    rail: q.get('rail') || 'left',
    notes: q.get('notes') || 'on',
    variant: q.get('variant') || 'a',
  };
  const html = document.documentElement;
  html.dataset.theme = P.theme; html.lang = P.lang === 'pseudo' ? 'en-XA' : P.lang; html.dataset.density = P.density;
  html.dataset.scale = P.scale; html.dataset.notes = P.notes;

  // lang=pseudo: İngilizce metin, çizimden sonra sözde dile çevrilir (render.js); crates/fa-ui/src/i18n.rs ile aynı algoritma.
  const EN = P.lang === 'en' || P.lang === 'pseudo';
  /** İki dilli metin: t('Türkçe', 'English'). */
  const t = (tr, en) => (EN ? en : tr);
  const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  /** Yüzde: TR "%62", EN "62%". */
  const pct = n => (EN ? `${n}%` : `%${n}`);
  /** Ondalık: TR "1,5", EN "1.5". */
  const dec = (n, d = 1) => (EN ? n.toFixed(d) : n.toFixed(d).replace('.', ','));
  const num = n => n.toLocaleString(EN ? 'en-US' : 'tr-TR');
  /** Çoğul: TR tek biçim, EN tekil/çoğul. */
  const pl = (n, tr, en1, enN) => (EN ? `${n} ${n === 1 ? en1 : enN}` : `${n} ${tr}`);

  const ic = (name, cls = '') => `<i class="ic ic-${name} ${cls}" aria-hidden="true"></i>`;
  /** Kısayol tuşu: k('⌘N') ya da k('⌘','⇧','R'). Görsel; ekran okuyucuya aria-keyshortcuts ile gider. */
  const k = (...keys) => `<kbd class="kbd" aria-hidden="true">${keys.map(esc).join('')}</kbd>`;
  /** aria-keyshortcuts değeri (WAI-ARIA: "Meta+Shift+Enter"; birden çok seçenek boşlukla). '⌘[ / ⌘]' iki kısayol verir. */
  const KEYN = { '↵': 'Enter', '⎋': 'Escape', 'Esc': 'Escape', '←': 'ArrowLeft', '→': 'ArrowRight', '↑': 'ArrowUp', '↓': 'ArrowDown', '⇥': 'Tab', '⌫': 'Backspace', '␣': 'Space' };
  const MODN = { '⌃': 'Control', '⌥': 'Alt', '⇧': 'Shift', '⌘': 'Meta' };
  // Akorlar (⌘K D gibi, arada boşluk) aria-keyshortcuts ile yazılamaz: o seçenek atlanır.
  const ks = s => (s || '').split(/\s*\/\s*/).map(one => {
    let mods = [], rest = one.trim();
    if (/\s/.test(rest)) return '';
    while (rest && MODN[rest[0]] && rest.length > 1) { mods.push(MODN[rest[0]]); rest = rest.slice(1); }
    return [...mods, KEYN[rest] || rest].join('+');
  }).filter(Boolean).join(' ') || undefined;
  const attrs = o => Object.entries(o || {}).filter(([, v]) => v !== undefined && v !== null && v !== false).map(([a, v]) => (v === true ? ` ${a}` : ` ${a}="${esc(v)}"`)).join('');

  /** Düğme. o: {kind:'primary'|'ghost'|'danger', sm, lg, icon, kbd, label (erişilebilir ad, görünen metin yoksa), disabled, cls, attrs} */
  function btn(text, o = {}) {
    const cls = ['btn', o.kind, o.sm && 'sm', o.lg && 'lg', o.cls].filter(Boolean).join(' ');
    // Görünen metin varsa ad odur (WCAG 2.5.3); ek bilgi yalnız ekran okuyucu metniyle eklenir.
    const a = { class: cls, type: 'button', 'aria-label': text ? undefined : o.label, 'aria-disabled': o.disabled ? 'true' : undefined, 'aria-keyshortcuts': o.kbd ? ks(o.kbd) : undefined, 'aria-pressed': o.pressed, 'aria-expanded': o.expanded, 'aria-haspopup': o.popup, ...o.attrs };
    return `<button${attrs(a)}>${o.icon ? ic(o.icon, 'sm') : ''}${text ? `<span>${text}</span>` : ''}${text && o.sr ? `<span class="sr-only">${o.sr}</span>` : ''}${o.kbd ? k(o.kbd) : ''}${o.after || ''}</button>`;
  }
  /** İkon düğmesi: ad zorunlu. */
  function ib(icon, label, o = {}) {
    const a = { class: ['ibtn', o.sm && 'sm', o.on && 'on', o.cls].filter(Boolean).join(' '), type: 'button', 'aria-label': label, title: o.kbd ? `${label} (${o.kbd})` : label, 'aria-keyshortcuts': o.kbd ? ks(o.kbd) : undefined, 'aria-pressed': o.pressed, 'aria-expanded': o.expanded, 'aria-haspopup': o.popup, ...o.attrs };
    return `<button${attrs(a)}>${ic(icon, o.sm ? 'sm' : '')}${o.badge ? `<span class="badge" aria-hidden="true">${o.badge}</span>` : ''}</button>`;
  }
  const tag = (text, kind = '') => `<span class="tag ${kind}">${text}</span>`;
  const chip = (text, o = {}) => (o.button ? `<button type="button" class="chip ${o.on ? 'on' : ''}" aria-pressed="${o.on ? 'true' : 'false'}">${o.label ? `<span class="sr-only">${o.label}</span>` : ''}${o.icon ? ic(o.icon, 'xs') : ''}${text}</button>` : `<span class="chip ${o.on ? 'on' : ''}">${o.icon ? ic(o.icon, 'xs') : ''}${text}</span>`);
  /** Bölümlü seçici. items: [[değer, metin, ikon?]]; tek seçim (radiogroup). */
  function seg(label, items, sel) {
    return `<div class="seg" role="radiogroup" aria-label="${esc(label)}">${items.map(([v, txt, icn]) => `<button type="button" role="radio" aria-checked="${v === sel}">${icn ? ic(icn, 'xs') : ''}${txt}</button>`).join('')}</div>`;
  }
  const toggle = (label, on) => `<button type="button" class="toggle" role="switch" aria-checked="${on ? 'true' : 'false'}" aria-label="${esc(label)}"></button>`;
  const check = (label, on) => `<button type="button" class="check" role="checkbox" aria-checked="${on}" aria-label="${esc(label)}">${on === true ? ic('check', 'xs') : on === 'mixed' ? ic('minus', 'xs') : ''}</button>`;
  const radio = (label, on) => `<button type="button" class="radio" role="radio" aria-checked="${on ? 'true' : 'false'}" aria-label="${esc(label)}"></button>`;
  /** Metin alanı. */
  function field(label, o = {}) {
    const id = 'f' + Math.random().toString(36).slice(2, 8);
    const lab = o.hideLabel ? '' : `<label class="label" for="${id}">${label}</label>`;
    const input = o.area
      ? `<textarea id="${id}" rows="${o.rows || 3}" placeholder="${esc(o.ph || '')}" ${o.hideLabel ? `aria-label="${esc(label)}"` : ''} ${o.err ? 'aria-invalid="true"' : ''} style="resize:none;width:100%">${o.value || ''}</textarea>`
      : `<input id="${id}" value="${esc(o.value || '')}" placeholder="${esc(o.ph || '')}" ${o.hideLabel ? `aria-label="${esc(label)}"` : ''} ${o.err ? 'aria-invalid="true"' : ''}${o.mono ? ' class="mono"' : ''}>`;
    return `<div class="col gap-1">${lab}<div class="field ${o.area ? 'area' : ''} ${o.focus ? 'focus' : ''} ${o.err ? 'err' : ''}">${o.icon ? ic(o.icon, 'sm tx-3') : ''}${input}${o.end || ''}</div>${o.help ? `<div class="help ${o.err ? 'err' : ''}">${o.help}</div>` : ''}</div>`;
  }
  /** Açılır seçici (combobox görünümü). Kullanılan değer her zaman yazılı. */
  function select(label, value, o = {}) {
    const lab = o.hideLabel ? '' : `<span class="label">${label}</span>`;
    return `<div class="col gap-1">${lab}<button type="button" class="field select" aria-haspopup="listbox" aria-expanded="false"><span class="sr-only">${label}:</span>${o.icon ? ic(o.icon, 'sm tx-3') : ''}<span class="grow ell" style="text-align:left">${value}</span>${o.badge || ''}${ic('chev-d', 'sm')}</button>${o.help ? `<div class="help ${o.err ? 'err' : ''}">${o.help}</div>` : ''}</div>`;
  }
  const stripTags = s => String(s).replace(/<[^>]*>/g, '').replace(/\s+/g, ' ').trim();

  /** Durum hapı. kind: run|wait|sub|halt|limit|done|err|idle. */
  const ST_ICON = { run: null, wait: 'shield', sub: 'layers', halt: 'pause', limit: 'clock', done: 'check', err: 'alert', idle: null, q: 'question' };
  function st(kind, text) {
    const i = ST_ICON[kind];
    return `<span class="st ${kind === 'q' ? 'wait' : kind}">${i ? ic(i) : `<span class="dot ${kind}" aria-hidden="true"></span>`}${text}</span>`;
  }
  /** Avatar: renk sınıfı + baş harfler + araç işareti. Süs: aria-hidden. */
  const av = (a, size = '') => `<span class="av ${size} ${a.c} ${a.state === 'run' ? 'run' : ''}" aria-hidden="true">${a.ini}<span class="tool">${a.toolMark || ''}</span></span>`;

  /** Boş / yükleniyor / hata bloğu. */
  function empty(o) {
    return `<div class="empty" ${o.role ? `role="${o.role}"` : ''}>${o.glyph !== false ? `<div class="glyph ${o.tone || ''}">${ic(o.icon || 'spark', 'lg')}</div>` : ''}<h2>${o.title}</h2>${o.text ? `<p>${o.text}</p>` : ''}${o.acts ? `<div class="acts">${o.acts}</div>` : ''}${o.extra || ''}</div>`;
  }
  const skel = (w, cls = '') => `<div class="skel ${cls}" style="width:${w}" aria-hidden="true"></div>`;
  function loadingBlock(label) {
    return `<div class="col gap-3" role="status" aria-live="polite" style="padding:16px"><span class="sr-only">${label}</span>${skel('42%', 'lg')}${skel('88%')}${skel('76%')}${skel('64%')}${skel('100%', 'blk')}${skel('70%')}${skel('82%')}</div>`;
  }
  const note = (text, style) => `<div class="note" aria-hidden="true" style="${style}">${text}</div>`;
  const pin = (n, style) => `<div class="pin-n" aria-hidden="true" style="${style}">${n}</div>`;

  /* ---------- kayıt ---------- */
  const STATES = {
    normal: () => t('Normal', 'Normal'),
    bos: () => t('Boş', 'Empty'),
    yukleniyor: () => t('Yükleniyor', 'Loading'),
    hata: () => t('Hata', 'Error'),
    cok: () => t('Çok veri', 'Lots of data'),
  };
  const screens = {};
  function screen(def) { screens[def.id] = def; }

  window.F = { P, EN, t, esc, pct, dec, num, pl, ic, k, ks, attrs, btn, ib, tag, chip, seg, toggle, check, radio, field, select, st, av, empty, skel, loadingBlock, note, pin, stripTags, STATES, screens, screen };
})();
