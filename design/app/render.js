/* view.html'nin son adımı: istenen ekranı ve durumu çizer. */
(function () {
  const { P, t } = F;
  const def = F.screens[P.screen];
  const root = document.getElementById('root');
  if (!def) { root.innerHTML = `<p style="padding:40px">${t('Ekran yok', 'No such screen')}: ${F.esc(P.screen)}</p>`; return; }
  const state = def.states.includes(P.state) ? P.state : 'normal';
  const sname = (F.STATES[state] && F.STATES[state]()) || (def.extra && def.extra[state] && t(...def.extra[state])) || state;
  document.title = `${t(...def.title)} · ${sname} · Faustian`;
  if (def.css) { const st = document.createElement('style'); st.textContent = def.css; document.head.appendChild(st); }
  root.innerHTML = def.render(state);
  // Bileşik denetimler tek Tab durağıdır (roving tabindex): seçili öğe (yoksa ilki) 0, ötekiler -1; içinde oklarla gezilir.
  const GROUPS = { tablist: '[role="tab"]', radiogroup: '[role="radio"]', listbox: '[role="option"]', tree: '[role="treeitem"]', menu: '[role^="menuitem"]', menubar: '[role^="menuitem"]' };
  for (const [role, item] of Object.entries(GROUPS)) for (const g of root.querySelectorAll(`[role="${role}"]`)) {
    const items = [...g.querySelectorAll(item)].filter(e => e.closest(`[role="${role}"]`) === g);
    if (items.length < 2) continue;
    const cur = items.find(e => e.getAttribute('tabindex') === '0' || e.matches('[aria-selected="true"], [aria-checked="true"], [aria-current]:not([aria-current="false"])')) || items[0];
    for (const e of items) e.setAttribute('tabindex', e === cur ? '0' : '-1');
  }
  if (P.lang === 'pseudo') F.pseudoizeDom(document.body);
  // Bölme başlıklarındaki çipler sığmıyorsa katlanır (s928ih); çizilen yazıyla, sözde dilde çevrildikten sonra ölçülür.
  F.fitHeadChips(root);
  document.body.dataset.ready = '1';
})();
