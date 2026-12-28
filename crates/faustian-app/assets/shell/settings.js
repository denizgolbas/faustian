// The settings (design/app/screens/ayarlar.js) beside the rail, opened with the window's ⌘, and
// its "Ayarlar…" (the page's `route: "settings"`). The nav has one section, "Ajanlar ve
// hesaplar". In it, "Hesap başına varsayılan model": the model each account's new chats start on
// (`accountModel {id, model}`, the card's `defaultModel` through `accounts.update`). And
// "Ajanlar arası erişim": the hub's reach setting
// (ask, linked, all; `reach.set`) and the pairs of chats the owner chose "Her zaman izin ver" for
// on a card, each with "Kaldır" (`reach.unlink`). Then "Ajanlar ajan başlatabilsin" (v2's
// switch; `reachMayStart {on}`, reach.set's `mayStart`) and "Ajanlar proje açabilsin" (v2's
// `faustian.projects.agentsMayCreate`; `reachMayCreate {on}`, reach.set's `mayCreateProjects`,
// off until turned on here). The data is the pane's `areaData.settings`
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
        models: 'Hesap başına varsayılan model',
        modelsHelp: 'Model seçilmeden açılan yeni sohbetler bu modelle başlar; her sohbet kendi seçimini değiştirebilir.',
        account: 'Hesap', model: 'Varsayılan model', toolOwn: 'Aracın varsayılanı',
        noModels: 'Modeller, bu hesapla bir ajan açılınca burada görünür.',
        modelSaved: (a, m) => m ? `Kaydedildi; ${a} hesabının yeni sohbetleri ${m} ile başlar.` : `Kaydedildi; ${a} hesabının yeni sohbetleri aracın varsayılanıyla başlar.`,
        notSaved: (why) => `Kaydedilemedi: ${why}`,
        mayStart: 'Ajanlar ajan başlatabilsin', mayStartHelp: 'Kendi klasörlerinde ya da bilinen bir projede',
        mayCreate: 'Ajanlar proje açabilsin',
        mayCreateHelp: 'Yalnız var olan bir klasörde: kendi klasöründe, onun içindeki bir klasörde ya da ulaşabildiği bir sohbetin klasöründe',
        on: 'Açık', off: 'Kapalı',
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
        models: 'Default model per account',
        modelsHelp: 'New chats opened without a model start on this one; every chat can change its own choice.',
        account: 'Account', model: 'Default model', toolOwn: "The tool's default",
        noModels: 'Its models show here once a chat is opened with this account.',
        modelSaved: (a, m) => m ? `Saved; ${a}'s new chats start on ${m}.` : `Saved; ${a}'s new chats start on the tool's default.`,
        notSaved: (why) => `Could not save: ${why}`,
        mayStart: 'Agents may start agents', mayStartHelp: 'In their own folder or in a known project',
        mayCreate: 'Agents may create projects',
        mayCreateHelp: 'Only in a folder that exists: their own, one inside it, or the folder of a chat they may reach',
        on: 'On', off: 'Off',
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

  /** The model a choice names: its name among the account's models, else its value. */
  function modelName(a, value) {
    const m = (a.models || []).find((x) => x.value === value);
    return m ? m.name : value;
  }

  /** "Hesap başına varsayılan model": each account with the model its new chats start on, picked
   * among the models its agents offered ("" for the tool's own); one written at a time. */
  function models(accounts, busy, post) {
    const set = el('div', 'fa-sx-set fa-sx-models');
    set.setAttribute('role', 'group');
    set.setAttribute('aria-label', W.models);
    set.append(el('span', 'nm', W.models), el('span', 'hl', W.modelsHelp));
    const table = el('table', 'fa-sx-tbl');
    table.setAttribute('aria-label', W.models);
    const head = el('tr');
    head.append(el('th', null, W.account), el('th', null, W.model));
    const thead = el('thead');
    thead.append(head);
    const body = el('tbody');
    for (const a of accounts) {
      const tr = el('tr');
      tr.dataset.account = a.id;
      const pick = el('select');
      pick.dataset.k = `model:${a.id}`;
      pick.setAttribute('aria-label', `${W.model} · ${a.label}`);
      const now = busy && busy.model === a.id ? busy.to : (a.defaultModel || '');
      const offer = [['', W.toolOwn], ...(a.models || []).filter((m) => m.value !== 'default').map((m) => [m.value, m.name])];
      if (now && !offer.some(([v]) => v === now)) { offer.push([now, now]); }
      for (const [value, name] of offer) {
        const o = el('option', null, name);
        o.value = value;
        o.selected = value === now;
        pick.append(o);
      }
      pick.disabled = !!busy;
      pick.addEventListener('change', () => {
        sent = 'model';
        post({ op: 'accountModel', id: a.id, model: pick.value });
      });
      const cell = el('td', 'fa-sx-pick');
      cell.append(pick);
      if (!(a.models || []).some((m) => m.value !== 'default')) { cell.append(el('span', 'quiet', W.noModels)); }
      tr.append(el('td', 'ell', a.label), cell);
      body.append(tr);
    }
    table.append(thead, body);
    set.append(table);
    return set;
  }

  /** A switch of the reach setting (`key` in reach.get's answer, `op {on}` to the pane); none
   *  while it is being read. On as the hub has it, else as `fallback`: "Ajanlar ajan
   *  başlatabilsin" is on until turned off (v2), "Ajanlar proje açabilsin" off until turned on. */
  function toggle(reach, busy, post, { key, op, name, help, cls, fallback }) {
    const set = el('div', `fa-sx-set ${cls}`);
    set.setAttribute('role', 'group');
    set.setAttribute('aria-label', name);
    const text = el('span', 'fa-sx-optt');
    text.append(el('span', 'nm', name), el('span', 'hl', help));
    const had = typeof reach[key] === 'boolean' ? reach[key] : fallback;
    const on = busy && typeof busy[key] === 'boolean' ? busy[key] : had;
    const sw = el('button', `fa-sx-switch${on ? ' on' : ''}`);
    sw.type = 'button';
    sw.setAttribute('role', 'switch');
    sw.setAttribute('aria-checked', on ? 'true' : 'false');
    sw.setAttribute('aria-label', name);
    sw.dataset.k = key;
    sw.disabled = !!busy;
    sw.append(el('i'));
    sw.addEventListener('click', () => { sent = key; post({ op, on: !on }); });
    const row = el('div', 'fa-sx-row');
    row.append(text, el('span', 'fa-sx-now', on ? W.on : W.off), sw);
    set.append(row);
    return set;
  }

  /** What the last change said: the pair removed, the model written, or why it was not done. */
  function said(note, accounts) {
    if (!note) { return null; }
    if (note.removed) { return el('p', 'fa-sx-said', W.removed); }
    if (note.model && !note.error) {
      const a = accounts.find((x) => x.id === note.model) || { id: note.model, label: note.model };
      return el('p', 'fa-sx-said', W.modelSaved(a.label, a.defaultModel ? modelName(a, a.defaultModel) : ''));
    }
    if (note.error && note.model) {
      const p = el('p', 'fa-sx-err', W.notSaved(note.error));
      p.setAttribute('role', 'alert');
      return p;
    }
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
    const set = el('div', 'fa-sx-set fa-sx-reach');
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
    // design/'s order: the default model per account first, then whom agents may reach; what the
    // last change said goes under the setting it was made in.
    const accounts = Array.isArray(v.accounts) ? v.accounts : [];
    const note = said(v.note, accounts);
    const ofModels = !!(v.note && v.note.model);
    inner.append(head);
    if (accounts.length) {
      const m = models(accounts, v.busy, post);
      if (note && ofModels) { m.append(note); }
      inner.append(m);
    }
    inner.append(set);
    if (reach) {
      inner.append(
        pairs(reach, v.busy, post),
        toggle(reach, v.busy, post, { key: 'mayStart', op: 'reachMayStart', name: W.mayStart, help: W.mayStartHelp, cls: 'fa-sx-start', fallback: true }),
        toggle(reach, v.busy, post, { key: 'mayCreateProjects', op: 'reachMayCreate', name: W.mayCreate, help: W.mayCreateHelp, cls: 'fa-sx-create', fallback: false }),
      );
    }
    if (note && !ofModels) { inner.append(note); }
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
