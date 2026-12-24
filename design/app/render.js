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
  document.body.dataset.ready = '1';
})();
