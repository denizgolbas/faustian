// Sayfada çalışan denetimler (page.evaluate ile gönderilir; dış değişkene dayanmaz).
// check.mjs ve selftest.mjs kullanır.

/** Görünen her metin parçası ve boş alanların yer tutucuları: satır kutuları (CSS px), gereken kontrast.
 *  Ölçülmeyenler, nedeniyle sayılır: ekran okuyucuya özel (.sr-only), etkin olmayan arayüz (inert, devre dışı;
 *  WCAG 1.4.3 istisnası), resmin parçası olan metin (role=img: ajanın tarayıcısı, cihaz ekranı), salt emoji. */
export function textItems() {
  const vw = innerWidth, vh = innerHeight;
  const clipR = q => {
    const l = Math.max(0, q.left), t = Math.max(0, q.top), r = Math.min(vw, q.right), b = Math.min(vh, q.bottom);
    return r - l >= 2 && b - t >= 4 ? { l, t, r, b } : null;
  };
  const path = el => {
    const p = [];
    for (let e = el; e && e !== document.body && p.length < 4; e = e.parentElement) {
      const c = typeof e.className === 'string' && e.className.trim() ? '.' + e.className.trim().split(/\s+/).slice(0, 2).join('.') : '';
      p.unshift(e.tagName.toLowerCase() + c);
    }
    return p.join(' > ');
  };
  const need = cs => { const px = parseFloat(cs.fontSize), w = Number(cs.fontWeight); return px >= 24 || (w >= 700 && px >= 18.66) ? 3 : 4.5; };
  const items = [], skipped = { srOnly: 0, inactive: 0, image: 0, emoji: 0, invisible: 0, covered: 0 };
  // açık bir menü ya da açılır pencere (dolu zeminli) yazının bir kısmını örtüyorsa: o yazı o an okunmaz, ölçülmez.
  // Saydam örtüler (perde, solma, sürükleme) örtmüş sayılmaz: onların altı ölçülür.
  const opaqueOver = (el, x, y) => {
    const hit = document.elementFromPoint(x, y);
    if (!hit || hit === el || el.contains(hit) || hit.contains(el)) return false;
    for (let h = hit; h && !h.contains(el); h = h.parentElement) {
      const hs = getComputedStyle(h);
      const m = hs.backgroundColor.match(/rgba?\(([^)]+)\)/);
      const a = m ? (m[1].split(/[ ,/]+/).filter(Boolean)[3] ?? 1) : 0;
      if (Number(a) >= 0.99 && Number(hs.opacity) >= 0.99) return true;
    }
    return false;
  };
  const tw = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let n; (n = tw.nextNode());) {
    const s = n.textContent;
    if (!s.trim()) continue;
    const el = n.parentElement;
    if (!el || el.closest('script, style, noscript')) continue;
    if (el.closest('.sr-only')) { skipped.srOnly++; continue; }
    if (!el.checkVisibility({ visibilityProperty: true, opacityProperty: true })) { skipped.invisible++; continue; }
    if (el.closest('[inert], [aria-disabled="true"], :disabled')) { skipped.inactive++; continue; }
    if (el.closest('[role="img"]')) { skipped.image++; continue; }
    if (/^[\p{Extended_Pictographic}\p{Emoji_Component}\s‍️]+$/u.test(s.trim()) && !/[0-9#*]/.test(s)) { skipped.emoji++; continue; }
    const cs = getComputedStyle(el);
    const r = document.createRange(); r.selectNodeContents(n);
    const all = [...r.getClientRects()].filter(q => q.width >= 1 && q.height >= 1);
    // görünen kısım: kesen bütün kapların kutusuyla kesişim. Yarısından azı görünen satır, kaydırılıp çıkmış sayılır.
    const boxes = [];
    for (let a = el; a && a !== document.documentElement; a = a.parentElement) {
      const acs = getComputedStyle(a);
      if (acs.overflowX === 'visible' && acs.overflowY === 'visible') continue;
      const b = a.getBoundingClientRect();
      const z = a.offsetWidth ? b.width / a.offsetWidth : 1; // CSS zoom (büyük yazı): client* ölçüleri yakınlaştırılmamış gelir
      boxes.push({ x: acs.overflowX !== 'visible', y: acs.overflowY !== 'visible', l: b.left + a.clientLeft * z, t: b.top + a.clientTop * z, r: b.left + (a.clientLeft + a.clientWidth) * z, b: b.top + (a.clientTop + a.clientHeight) * z });
    }
    const rects = all.map(q => {
      const v = { left: q.left, right: q.right, top: q.top, bottom: q.bottom };
      for (const c of boxes) {
        if (c.x) { v.left = Math.max(v.left, c.l); v.right = Math.min(v.right, c.r); }
        if (c.y) { v.top = Math.max(v.top, c.t); v.bottom = Math.min(v.bottom, c.b); }
      }
      return v.bottom - v.top >= (q.bottom - q.top) * 0.5 ? clipR(v) : null;
    }).filter(Boolean);
    if (!rects.length) { skipped.invisible++; continue; }
    if (rects.some(q => { const y = (q.t + q.b) / 2; for (let x = q.l + 2; x < q.r - 1; x += 6) if (opaqueOver(el, x, y)) return true; return false; })) { skipped.covered++; continue; }
    // üç noktayla kısaltılan bir kabın içinde mi? (üç noktadan sonrası çizilmez; o kısmın pikseli yoktur)
    let ellipsized = false;
    for (let a = el; a && a !== document.body; a = a.parentElement) {
      const acs = a === el ? cs : getComputedStyle(a);
      if (acs.textOverflow === 'ellipsis' && acs.overflowX !== 'visible' && a.scrollWidth > a.clientWidth + 1) { ellipsized = true; break; }
    }
    items.push({ ellipsized, text: s.trim().slice(0, 60), min: need(cs), px: parseFloat(cs.fontSize), lh: parseFloat(cs.lineHeight) || parseFloat(cs.fontSize) * 1.3, rects, sel: path(el), kind: 'text' });
  }
  for (const el of document.querySelectorAll('input[placeholder], textarea[placeholder]')) {
    if (el.value || !el.placeholder || el.closest('[inert], .sr-only') || el.disabled) continue;
    if (!el.checkVisibility({ visibilityProperty: true, opacityProperty: true })) continue;
    const b = el.getBoundingClientRect(), cs = getComputedStyle(el);
    const q = clipR({ left: b.left + parseFloat(cs.paddingLeft) + parseFloat(cs.borderLeftWidth), right: b.right - parseFloat(cs.paddingRight) - parseFloat(cs.borderRightWidth), top: b.top + parseFloat(cs.paddingTop) + parseFloat(cs.borderTopWidth), bottom: b.bottom - parseFloat(cs.paddingBottom) - parseFloat(cs.borderBottomWidth) });
    if (q) items.push({ text: '[yer tutucu] ' + el.placeholder.slice(0, 50), min: need(cs), px: parseFloat(cs.fontSize), lh: q.b - q.t, rects: [q], sel: path(el), kind: 'placeholder' });
  }
  return { items, skipped };
}

/** Metni saydam yapan stil: ikinci çekimde yalnız yazı kaybolur, geri kalan her şey (maske, örtü, gölge, degrade) yerinde kalır. */
export const HIDE_TEXT_CSS = `*, *::before, *::after { color: transparent !important; -webkit-text-fill-color: transparent !important; text-shadow: none !important; text-decoration-color: transparent !important; caret-color: transparent !important; }
::placeholder { color: transparent !important; -webkit-text-fill-color: transparent !important; }`;

/** Kırpma ve taşma. Metin satırı bazında:
 *  - yatayda, kesen kap üç nokta (…) çizmiyorsa, yatay kayan bir alan değilse (overflow-x auto/scroll, kod, terminal, [data-scroll-x]) hata;
 *  - dikeyde, kesen kap kayan bir alan değilse (overflow-y auto/scroll, [data-scroll]) ve yüksekliği satır yüksekliğinin üç katından azsa hata
 *    (denetim ya da tek satırlık kutu dikeyde kesilmiş demektir; uzun bir listenin alt kenarı kaydırmayı gösterir, hata değil);
 *  - bir denetimin (düğme, sekme, etiket…) metni denetimin kutusundan dışarı taşıyorsa hata;
 *  - eylem adı (düğme, sekme, durum, etiket) üç noktayla bile kesilemez;
 *  - bir denetim kesen en yakın kabın dışına taşıyorsa (kısmen ya da tamamen görünmez) hata. */
export function clipCheck() {
  const out = [];
  const ACTION = '.btn, .tab, .htab, .nav, .chip, .st, .tag, .kbd, .risk, .pick, .seg > *, .menu .it, .label, h1, h2, h3, .badge';
  const CONTROL = 'button, a[href], [role="button"], [role="tab"], [role="option"], [role="menuitem"], [role="menuitemradio"], [role="menuitemcheckbox"], [role="switch"], [role="checkbox"], [role="radio"], .tag, .badge, .chip, .kbd, .st';
  const SCROLLX = 'pre, code, .code, .term, .diffgrid, .mini-diff, .mono, [data-scroll-x], [role="textbox"]';
  const clippers = el => {
    const res = [];
    for (let a = el.parentElement; a && a !== document.documentElement; a = a.parentElement) {
      const cs = getComputedStyle(a);
      const ox = cs.overflowX !== 'visible', oy = cs.overflowY !== 'visible';
      if (!ox && !oy) continue;
      const b = a.getBoundingClientRect();
      const z = a.offsetWidth ? b.width / a.offsetWidth : 1; // CSS zoom (büyük yazı): client* ölçüleri yakınlaştırılmamış gelir
      const box = { l: b.left + a.clientLeft * z, t: b.top + a.clientTop * z, r: b.left + (a.clientLeft + a.clientWidth) * z, b: b.top + (a.clientTop + a.clientHeight) * z };
      res.push({ a, cs, ox, oy, box });
    }
    return res;
  };
  const tw = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const seen = new Set();
  for (let n; (n = tw.nextNode());) {
    if (!n.textContent.trim()) continue;
    const el = n.parentElement;
    if (!el || el.closest('.sr-only, script, style, [aria-hidden="true"] .kbd')) continue;
    if (!el.checkVisibility({ visibilityProperty: true, opacityProperty: true })) continue;
    const r = document.createRange(); r.selectNodeContents(n);
    const rects = [...r.getClientRects()].filter(q => q.width >= 1 && q.height >= 1);
    if (!rects.length) continue;
    const txt = n.textContent.trim().slice(0, 60);
    const cls = typeof el.className === 'string' ? el.className.slice(0, 40) : el.tagName;
    const push = (why, amt = 0) => { const key = why + '|' + txt; if (!seen.has(key)) { seen.add(key); out.push({ why, text: txt, cls, px: Math.round(amt) }); } };
    const cl = clippers(n); // metnin kendi öğesinden dışa doğru
    const own = getComputedStyle(el);
    const zEl = el.offsetWidth ? el.getBoundingClientRect().width / el.offsetWidth : 1;
    const lh = (parseFloat(own.lineHeight) || parseFloat(own.fontSize) * 1.3) * (isFinite(zEl) && zEl > 0 ? zEl : 1);
    let fullyHidden = true;
    for (const q0 of rects) {
      let hidden = false;
      const q = { left: q0.left, right: q0.right, top: q0.top, bottom: q0.bottom };
      for (const c of cl) {
        const cutX = c.ox && (q.right > c.box.r + 1 || q.left < c.box.l - 1);
        const cutY = c.oy && (q.bottom > c.box.b + 1 || q.top < c.box.t - 1);
        const outX = c.ox && (q.left >= c.box.r - 1 || q.right <= c.box.l + 1);
        const outY = c.oy && (q.top >= c.box.b - 1 || q.bottom <= c.box.t + 1);
        if (outX || outY) {
          // satır tamamen kabın dışında: kaydırılmış içerik (hata değil) — ama kesen, denetimin kendisi ya da içindeki bir kapsa
          // denetimin adı hiç görünmüyor demektir
          const ctl0 = el.closest(CONTROL);
          if (ctl0 && (c.a === ctl0 || ctl0.contains(c.a))) push('denetimin yazısı tamamen kesildi');
          hidden = true; break;
        }
        if (cutX) {
          const ellipsis = c.cs.textOverflow === 'ellipsis';
          const scroll = /auto|scroll/.test(c.cs.overflowX) || c.a.closest(SCROLLX) || el.closest(SCROLLX);
          if (ellipsis) { if (el.closest(ACTION) && !el.closest('.ell')) push('eylem adı kesildi (…)'); }
          else if (!scroll) push('metin kabından taşıp kesiliyor (… yok)', Math.max(q.right - c.box.r, c.box.l - q.left));
        }
        if (cutY) {
          const scroll = /auto|scroll/.test(c.cs.overflowY) || c.a.closest('[data-scroll]');
          const clamp = c.cs.webkitLineClamp && c.cs.webkitLineClamp !== 'none';
          if (!scroll && !clamp && c.box.b - c.box.t < 3 * lh) push('metin dikeyde kesiliyor', Math.max(q.bottom - c.box.b, c.box.t - q.top));
        }
        // dıştaki kaplar, bu kabın bıraktığı görünen kısma bakar
        if (c.ox) { q.left = Math.max(q.left, c.box.l); q.right = Math.min(q.right, c.box.r); }
        if (c.oy) { q.top = Math.max(q.top, c.box.t); q.bottom = Math.min(q.bottom, c.box.b); }
      }
      if (!hidden) fullyHidden = false;
    }
    if (fullyHidden) continue;
    // metin, denetimin kutusundan dışarı taşıyor mu?
    // (yalnız görünen kısmı: denetimin içindeki bir kap metni üç noktayla kesiyorsa taşma yoktur)
    const ctl = el.closest(CONTROL);
    if (ctl) {
      const b = ctl.getBoundingClientRect();
      const inner = cl.filter(c => ctl.contains(c.a));
      const vis = rects.map(q => inner.reduce((v, c) => ({ left: c.ox ? Math.max(v.left, c.box.l) : v.left, right: c.ox ? Math.min(v.right, c.box.r) : v.right, top: c.oy ? Math.max(v.top, c.box.t) : v.top, bottom: c.oy ? Math.min(v.bottom, c.box.b) : v.bottom }), { left: q.left, right: q.right, top: q.top, bottom: q.bottom })).filter(v => v.right > v.left && v.bottom > v.top);
      if (vis.some(q => q.right > b.right + 1 || q.left < b.left - 1 || q.bottom > b.bottom + 2 || q.top < b.top - 2)) push('metin denetimin dışına taşıyor', Math.max(0, ...vis.map(q => Math.max(q.right - b.right, b.left - q.left, q.bottom - b.bottom, b.top - q.top))));
    }
  }
  // denetim, kesen en yakın kabın kenarını geçiyor mu?
  const CTRL = 'button, a[href], input, select, textarea, [role="button"], [role="tab"], [role="switch"], [role="checkbox"], [role="radio"], [role="option"], [role="menuitem"], [role="textbox"]';
  for (const el of document.querySelectorAll(CTRL)) {
    if (el.closest('[aria-hidden="true"], .sr-only, [inert]')) continue;
    if (!el.checkVisibility({ visibilityProperty: true })) continue;
    const r = el.getBoundingClientRect();
    if (!r.width || !r.height) continue;
    const name = (el.textContent.trim() || el.getAttribute('aria-label') || el.getAttribute('placeholder') || '').slice(0, 60);
    const cls = String(el.className).slice(0, 40);
    // dışa doğru her kesen kap: denetim tamamen dışındaysa kaydırılmış içeriktir (görünmez, hata değil);
    // kenarını geçiyorsa ve kap kayan bir alan değilse hata
    for (let a = el.parentElement; a; a = a.parentElement) {
      const cs = getComputedStyle(a);
      const ox = cs.overflowX !== 'visible', oy = cs.overflowY !== 'visible';
      if (!ox && !oy) continue;
      const b = a.getBoundingClientRect();
      if ((ox && (r.left >= b.right || r.right <= b.left)) || (oy && (r.top >= b.bottom || r.bottom <= b.top))) break;
      const sx = /auto|scroll/.test(cs.overflowX) || !!a.closest('[data-scroll-x]');
      const sy = /auto|scroll/.test(cs.overflowY) || !!a.closest('[data-scroll]') || b.height >= 3 * r.height;
      if (ox && !sx && (r.right > b.right + 1 || r.left < b.left - 1)) { out.push({ why: 'denetim kabının kenarını geçiyor', text: name, cls, px: Math.round(Math.max(r.right - b.right, b.left - r.left)) }); break; }
      if (oy && !sy && (r.bottom > b.bottom + 1 || r.top < b.top - 1)) { out.push({ why: 'denetim kabının alt/üst kenarını geçiyor', text: name, cls }); break; }
    }
    if (r.right > innerWidth + 1 && !el.closest('[data-scroll-x]')) out.push({ why: 'denetim pencerenin dışına taşıyor', text: name, cls, px: Math.round(r.right - innerWidth) });
  }
  return out;
}

/** Klavye yapısı: pozitif tabindex yok; kip (aria-modal) açıkken arkası inert; bileşik denetimlerde tek Tab durağı
 *  (sekme listesi, radyo grubu, liste, ağaç, menü); F6 bölgeleri DOM'da ekrandaki okuma sırasıyla. */
export function keyCheck() {
  const out = [];
  const tabbable = el => el.tabIndex >= 0 && !el.closest('[inert]') && el.checkVisibility({ visibilityProperty: true }) && !el.disabled;
  const FOC = 'a[href], button, input, select, textarea, [tabindex], [contenteditable="true"]';
  const label = el => (el.textContent.trim() || el.getAttribute('aria-label') || el.tagName).slice(0, 50);
  for (const el of document.querySelectorAll('[tabindex]')) if (Number(el.getAttribute('tabindex')) > 0) out.push({ why: 'pozitif tabindex', text: label(el) });
  for (const d of document.querySelectorAll('[aria-modal="true"]')) {
    if (!d.checkVisibility({ visibilityProperty: true })) continue;
    // kipin parçası: kendisi ve içinden aria-controls / aria-owns ile bağlanan açılır öğeler (ör. seçicinin listesi)
    const owned = [...d.querySelectorAll('[aria-controls], [aria-owns]')].flatMap(e => (e.getAttribute('aria-controls') || e.getAttribute('aria-owns')).split(/\s+/)).map(id => document.getElementById(id)).filter(Boolean);
    const behind = [...document.querySelectorAll(FOC)].filter(e => !d.contains(e) && !owned.some(x => x.contains(e)) && tabbable(e));
    if (behind.length) out.push({ why: `kip açık ama arkası inert değil (${behind.length} odaklanabilir öğe)`, text: label(behind[0]) });
  }
  const GROUPS = { tablist: '[role="tab"]', radiogroup: '[role="radio"]', listbox: '[role="option"]', tree: '[role="treeitem"]', menu: '[role^="menuitem"]', menubar: '[role^="menuitem"]' };
  for (const [role, item] of Object.entries(GROUPS)) for (const g of document.querySelectorAll(`[role="${role}"]`)) {
    if (g.closest('[inert]')) continue;
    const stops = [...g.querySelectorAll(item)].filter(e => e.closest(`[role="${role}"]`) === g && tabbable(e));
    if (stops.length > 1) out.push({ why: `${role}: ${stops.length} Tab durağı (tek olmalı; oklarla gezilir)`, text: label(g).slice(0, 40) });
  }
  const regs = [...document.querySelectorAll('[data-region]')].filter(e => e.checkVisibility() && !e.closest('[inert]'));
  for (let i = 0; i + 1 < regs.length; i++) {
    const a = regs[i].getBoundingClientRect(), b = regs[i + 1].getBoundingClientRect();
    const above = b.bottom <= a.top + 1;
    const leftOf = !(b.bottom <= a.top || b.top >= a.bottom) && b.right <= a.left + 1;
    if (above || leftOf) out.push({ why: `F6 bölge sırası ekrandaki sırayla aynı değil (${regs[i].dataset.region} → ${regs[i + 1].dataset.region})`, text: (regs[i + 1].getAttribute('aria-label') || regs[i + 1].tagName) });
  }
  return out;
}

/** Odak halkası denetimi için örnek denetimler: türü başına bir tane (en çok `max`). */
export function focusSamples(max) {
  const FOC = 'a[href], button, input, select, textarea, [tabindex]:not([tabindex="-1"]), [role="tab"], [role="option"], [role="treeitem"], [role="radio"]';
  const seen = new Set(), out = [], perRegion = new Map();
  document.querySelectorAll('[data-fchk]').forEach(e => e.removeAttribute('data-fchk'));
  for (const el of document.querySelectorAll(FOC)) {
    if (el.closest('[inert], [aria-hidden="true"], .sr-only') || el.disabled || el.matches('.is-focus')) continue; // .is-focus: maket odağı zaten çiziyor
    if (!el.checkVisibility({ visibilityProperty: true, opacityProperty: true })) continue;
    const r = el.getBoundingClientRect();
    if (r.width < 4 || r.height < 4 || r.left < 8 || r.top < 8 || r.right > innerWidth - 8 || r.bottom > innerHeight - 8) continue;
    // üstünde başka bir şey var mı (örtü, menü)? Ortadaki nokta öğenin kendisine düşmeli.
    const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    if (!hit || !(el === hit || el.contains(hit))) continue;
    const reg = (el.closest('[data-region], [role="dialog"]') || document.body);
    const sig = [el.tagName, el.getAttribute('role') || '', el.classList[0] || ''].join('|');
    if (seen.has(sig) || (perRegion.get(reg) || 0) >= 4) continue;
    seen.add(sig); perRegion.set(reg, (perRegion.get(reg) || 0) + 1);
    el.setAttribute('data-fchk', String(out.length));
    out.push({ i: out.length, text: (el.textContent.trim() || el.getAttribute('aria-label') || el.tagName).slice(0, 40), x: Math.floor(r.left - 6), y: Math.floor(r.top - 6), w: Math.ceil(r.width + 12), h: Math.ceil(r.height + 12) });
    if (out.length >= max) break;
  }
  return out;
}

/** Ekranda gösterilen tuşlar (KLAVYE.md ile karşılaştırılır, check.mjs).
 *  shown: her `kbd` / `.kbd` öğesinin metni. ariaOnly: görünür tuşu olmayan `aria-keyshortcuts` değerleri, Mac yazımına çevrilmiş.
 *  mismatch: görünür tuşu olan öğede `aria-keyshortcuts` o tuşun karşılığı değil. */
export function keyLabels() {
  const REV = { Control: '⌃', Alt: '⌥', Shift: '⇧', Meta: '⌘', Enter: '↵', Escape: 'Esc', ArrowLeft: '←', ArrowRight: '→', ArrowUp: '↑', ArrowDown: '↓', Space: '␣', Backspace: '⌫' };
  const txt = e => (e.textContent || '').replace(/\s+/g, ' ').trim();
  const shown = [...new Set([...document.querySelectorAll('kbd, .kbd')].map(txt).filter(Boolean))];
  const ariaOnly = new Set();
  const mismatch = [];
  for (const el of document.querySelectorAll('[aria-keyshortcuts]')) {
    const v = el.getAttribute('aria-keyshortcuts');
    const k = el.querySelector('kbd, .kbd');
    const m = !k && /\(([^()]+)\)\s*$/.exec(el.getAttribute('title') || '');
    const label = k ? txt(k) : m ? m[1] : null;
    if (label) {
      const want = window.F.ks(label) || null;
      if (want !== v) mismatch.push({ label, aria: v, want, text: txt(el).slice(0, 40) || el.getAttribute('aria-label') });
    } else for (const one of v.split(' ')) ariaOnly.add(one.split('+').map(p => REV[p] || p).join(''));
  }
  // Görünür tuşu olup aria-keyshortcuts'u olmayan düğme (akor hariç: akor bu niteliğe yazılamaz).
  for (const el of document.querySelectorAll('button, [role=button], a[href]')) {
    const k = el.querySelector(':scope > kbd, :scope > .kbd');
    if (k && !el.hasAttribute('aria-keyshortcuts') && !/\s/.test(txt(k).replace(/\s*\/\s*/g, '/'))) mismatch.push({ label: txt(k), aria: null, want: window.F.ks(txt(k)) || null, text: txt(el).slice(0, 40) });
  }
  return { shown, ariaOnly: [...ariaOnly], mismatch };
}

/** Görünen her yazıda ve `title`/`placeholder` niteliğinde yazılmış tuşlar (⌘ ⌥ ⌃ ⇧ ya da Ctrl/Alt/Shift/Cmd yazımı).
 *  Düğme yazısı ve düz cümle dahil. Dönen: [{ key, win, ctx }]; win: Windows/Linux yazımı mı. */
export function keyMentions() {
  const K = '(?:F\\d{1,2}|Esc|Tab|Enter|Space|[A-Z0-9]|[↵←→↑↓⎋\\[\\]\\\\.,/`;\'=-])';
  const MAC = new RegExp(`[⌃⌥⇧⌘]+${K}`, 'g');
  const WIN = new RegExp(`\\b(?:Ctrl|Alt|Shift|Cmd|Option)(?:\\+(?:Ctrl|Alt|Shift|Cmd|Option))*\\+(?:F\\d{1,2}|Esc|Tab|Enter|Space|[A-Z0-9]|[←→↑↓\`\\\\.,/])(?![a-z])`, 'g');
  const CHORD = /^ ([⌃⌥⇧⌘]*(?:[A-Z0-9]|[←→↑↓]))(?![A-Za-z0-9])/;
  const out = [];
  const scan = (s, ctx) => {
    if (!s) return;
    for (const m of s.matchAll(MAC)) {
      let key = m[0];
      if (key === '⌘K') { const c = CHORD.exec(s.slice(m.index + key.length)); if (c) key += ' ' + c[1]; }
      // "⌘1…⌘9" gibi aralığın ikinci ucu ayrıca eşleşir; ikisi de denetlenir.
      out.push({ key, win: false, ctx: s.trim().slice(0, 60) });
    }
    for (const m of s.matchAll(WIN)) out.push({ key: m[0], win: true, ctx: s.trim().slice(0, 60) });
  };
  const vis = el => el && el.checkVisibility && el.checkVisibility({ opacityProperty: true, visibilityProperty: true });
  const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  // Bitişik metin düğümleri tek yazı sayılır (⌘ ve harf ayrı düğümlerde olabilir).
  const seen = new Set();
  for (let n; (n = w.nextNode());) {
    const p = n.parentElement;
    if (!p || seen.has(p) || !vis(p) || p.closest('script,style,.sr-only')) continue;
    seen.add(p);
    scan([...p.childNodes].filter(c => c.nodeType === 3).map(c => c.textContent).join(''), 'text');
  }
  for (const el of document.querySelectorAll('[title],[placeholder]')) if (vis(el)) { scan(el.getAttribute('title')); scan(el.getAttribute('placeholder')); }
  return out;
}
