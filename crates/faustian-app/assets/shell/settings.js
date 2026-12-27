// The settings (design/app/screens/ayarlar.js) beside the rail, opened with the window's ⌘, and
// its "Ayarlar…" (the page's `route: "settings"`). This first slice has one section in the nav,
// "Ajanlar ve hesaplar", and in it one setting, "Ajanlar arası erişim": the hub's reach setting
// (ask, linked, all; `reach.set`) and the pairs of chats the owner chose "Her zaman izin ver" for
// on a card, each with "Kaldır" (`reach.unlink`). The data is the pane's `areaData.settings`
// ({reach: reach.get's {reach, always, chats}, error, busy, note}); a pair's names come from its
// `chats`. Its words are in the page's language (`<html lang>`), as handover.js's are. Everything
// is built with el()/textContent.
(function () {
  'use strict';
  const FS = window.FaustianShell;
  if (!FS) { return; }
  const { el, svg } = FS;
  const tr = (document.documentElement.lang || 'tr').toLowerCase().startsWith('tr');
  const W = tr
    ? {
        title: 'Ayarlar', sections: 'Ayar bölümleri', content: 'Ayar içeriği', agents: 'Ajanlar ve hesaplar',
        reach: 'Ajanlar arası erişim',
        reachHelp: 'Bir ajan başka bir sohbete ulaşmak (okumak, mesaj göndermek, turu durdurmak) istediğinde ne olacağı.',
        options: [
          ['ask', 'Her seferinde sor', 'Her ulaşmada sohbette bir kart sorar.'],
          ['linked', 'Yalnız aynı işteki ajanlar', 'Aynı işteki ajanlar sormadan ulaşır; ötekiler için sorulur.'],
          ['all', 'Tüm ajanlar', 'Her ajan her sohbete sormadan ulaşır.'],
        ],
        always: 'Her zaman izin verilen sohbetler',
        none: 'Henüz yok. Bir kartta "Her zaman izin ver" dersen o iki sohbet burada görünür.',
        closed: '(kapalı)', unknown: 'Bilinmeyen sohbet', remove: 'Kaldır',
        removed: 'Kaldırıldı; bu iki sohbet arasında bir daha sorulur.',
        notRemoved: (why) => `Kaldırılamadı: ${why}`, reading: 'Okunuyor…',
      }
    : {
        title: 'Settings', sections: 'Settings sections', content: 'Settings content', agents: 'Agents and accounts',
        reach: 'Reach between agents',
        reachHelp: 'What happens when an agent wants to reach another chat (read it, send it a message, stop its turn).',
        options: [
          ['ask', 'Ask each time', 'A card in the chat asks you every time.'],
          ['linked', 'Only agents on the same work', 'Agents on the same work reach each other without asking; you are asked for the rest.'],
          ['all', 'All agents', 'Every agent reaches any chat without asking.'],
        ],
        always: 'Chats always allowed',
        none: 'None yet. Choose "Always allow" on a card and the two chats show here.',
        closed: '(closed)', unknown: 'Unknown chat', remove: 'Remove',
        removed: 'Removed; you will be asked again between these two chats.',
        notRemoved: (why) => `Could not remove: ${why}`, reading: 'Reading…',
      };

  const ICONS = {
    spark: [['path', { d: 'M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z' }]],
  };
  const icon = (name, size) => {
    const s = svg('svg', { width: size || 14, height: size || 14, viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.8, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }, ICONS[name].map(([t, a]) => svg(t, a)));
    s.setAttribute('aria-hidden', 'true');
    return s;
  };

  /** The page's own: what it asked of the pane last ("set" or "unlink"), so a refusal is said
   * in that one's words. */
  let sent = null;

  /** A chat of a pair by its key: its nickname, "(kapalı)" when closed, else "Bilinmeyen sohbet". */
  function chatName(chats, key) {
    const c = chats.find((x) => x && x.chat === key);
    if (!c || !c.nickname) { return W.unknown; }
    return c.closed ? `${c.nickname} ${W.closed}` : c.nickname;
  }

  /** The three choices of the setting, as a radio group; none chosen while it is being read. */
  function choices(reach, busy, post) {
    const group = el('div', 'fa-sx-opts');
    group.setAttribute('role', 'radiogroup');
    group.setAttribute('aria-label', W.reach);
    const now = busy && busy.reach ? busy.reach : reach ? reach.reach : null;
    for (const [id, name, hint] of W.options) {
      const row = el('label', `fa-sx-opt${now === id ? ' on' : ''}`);
      const input = el('input');
      input.type = 'radio';
      input.name = 'fa-sx-reach';
      input.value = id;
      input.checked = now === id;
      input.disabled = !reach || !!busy;
      input.dataset.k = `reach:${id}`;
      input.addEventListener('change', () => {
        if (input.checked && reach && id !== reach.reach) { sent = 'set'; post({ op: 'reachSet', reach: id }); }
      });
      const txt = el('span', 'fa-sx-optt');
      txt.append(el('span', 'nm', name), el('span', 'hl', hint));
      row.append(input, txt);
      group.append(row);
    }
    return group;
  }

  /** The pairs always allowed, each with "Kaldır", or what is said while there are none. */
  function pairs(reach, busy, post) {
    const box = el('div', 'fa-sx-pairs');
    box.setAttribute('role', 'group');
    box.setAttribute('aria-label', W.always);
    box.append(el('h3', null, W.always));
    const always = (reach && Array.isArray(reach.always)) ? reach.always : [];
    const chats = (reach && Array.isArray(reach.chats)) ? reach.chats : [];
    if (!always.length) {
      box.append(el('p', 'quiet fa-sx-none', W.none));
      return box;
    }
    const list = el('ul', 'fa-sx-list');
    for (const pair of always) {
      if (!Array.isArray(pair) || pair.length !== 2) { continue; }
      const [a, b] = pair;
      const li = el('li', 'fa-sx-pair');
      li.dataset.pair = `${a} ${b}`;
      const text = `${chatName(chats, a)} ↔ ${chatName(chats, b)}`;
      const go = el('button', 'btn sm', W.remove);
      go.type = 'button';
      go.dataset.k = `unlink:${a}:${b}`;
      go.setAttribute('aria-label', `${W.remove}: ${text}`);
      go.disabled = !!busy;
      go.addEventListener('click', () => { sent = 'unlink'; post({ op: 'reachUnlink', chats: [a, b] }); });
      li.append(el('span', 'ell', text), go);
      list.append(li);
    }
    box.append(list);
    return box;
  }

  /** What the last change said: the pair removed, or why it was not done. */
  function said(note) {
    if (!note) { return null; }
    if (note.removed) { return el('p', 'fa-sx-said', W.removed); }
    if (note.error) {
      const p = el('p', 'fa-sx-err', sent === 'unlink' ? W.notRemoved(note.error) : note.error);
      p.setAttribute('role', 'alert');
      return p;
    }
    return null;
  }

  /** The settings: the nav with its one section, then that section. */
  function screen(view, post) {
    const v = view || {};
    const reach = v.reach && typeof v.reach === 'object' ? v.reach : null;
    const had = document.activeElement && document.activeElement.closest && document.activeElement.closest('.fa-sx') ? document.activeElement.dataset.k : null;
    const root = el('section', 'panel fa-sx');
    const bar = el('div', 'fa-sx-bar');
    bar.append(el('h1', null, W.title));
    const body = el('div', 'fa-sx-body');
    const nav = el('nav', 'fa-sx-nav');
    nav.setAttribute('aria-label', W.sections);
    const here = el('button', 'fa-sx-sect');
    here.type = 'button';
    here.setAttribute('aria-current', 'page');
    here.append(icon('spark', 14), el('span', null, W.agents));
    nav.append(here);
    const main = el('section', 'fa-sx-main');
    main.setAttribute('aria-label', W.content);
    const inner = el('div', 'fa-sx-in');
    const head = el('div', 'fa-sx-h');
    head.append(el('h2', null, W.agents));
    const set = el('div', 'fa-sx-set');
    set.setAttribute('role', 'group');
    set.setAttribute('aria-label', W.reach);
    set.append(el('span', 'nm', W.reach), el('span', 'hl', W.reachHelp));
    if (v.error) {
      const e = el('p', 'fa-sx-err', v.error);
      e.setAttribute('role', 'alert');
      set.append(e);
    } else if (!reach) {
      set.append(el('p', 'quiet', W.reading));
    }
    set.append(choices(reach, v.busy, post));
    inner.append(head, set);
    if (reach) { inner.append(pairs(reach, v.busy, post)); }
    const note = said(v.note);
    if (note) { inner.append(note); }
    main.append(inner);
    body.append(nav, main);
    root.append(bar, body);
    // A redraw keeps the keyboard where it was (the choice, a pair's "Kaldır"), else on the
    // section; the pair it removed is gone, so the section then.
    if (had) {
      setTimeout(() => {
        const back = root.querySelector(`[data-k="${CSS.escape(had)}"]`);
        const to = [back, root.querySelector('input[name="fa-sx-reach"]:checked'), here].find((x) => x && !x.disabled);
        if (root.isConnected && to) { to.focus(); }
      }, 0);
    }
    return root;
  }

  /** What the page draws from besides the pane's view: it is drawn again when this changes. */
  function key() { return JSON.stringify([sent, tr]); }

  window.FaustianSettings = { screen, key };
})();
