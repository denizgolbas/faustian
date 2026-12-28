// Bekleyenler (design/app/screens/bekleyenler.js, ⌘I) beside the rail: the permission questions
// the open chats wait on and the questions work items' agents asked (`ITEM: ask`), oldest first,
// in a list (a listbox), and the one picked beside it with its chat, what it asks and its
// answers. The data is the pane's `areaData.pending` (fa-shell-pane `pending_of`).
//
// A permission row is `{chat, name, project, item, title, detail, toolKind, askedAt, options,
// code, writing, error}`, built from the hub's chat rows, so an answer given on the chat's own
// card takes the row away here too, and one given here (`pendingDecide {chat, item, option}`,
// the hub's `permission.answer`) closes the card there.
//
// A question row is `{kind: "question", chat, name, project, projectTitle, item, title, text,
// askedAt, writing, error}`, from the item's project. Its card is between v2's questionCard and
// design/'s form: "Evet", "Hayır", or an answer written in its box ("Gönder", ⌘↵ / Ctrl↵), sent
// as `pendingAnswer {project, item, text}` (the hub's `item.answer`, which gives it to the item's
// agent). Nothing is sent empty or over 4000, measured trimmed as it is sent (the pane does not
// send it either). A row's key is `keyOf`'s: an item's id may be a permission's.
//
// Keys, only while the list or the picked one's card has the keyboard (never in a text box, and
// the chat's own card keeps its keys): J / K or ↓ / ↑ move; Y allows once, N rejects (on a
// question: "Evet", "Hayır"); ↵ (on the list) opens the chat. "Hep izin ver" (A) and "Sor" (S)
// are shown but off: the hub does not take them yet. Its words are in the page's language
// (`<html lang>`), as settings.js's are. Everything is built with el()/textContent.
(function () {
  'use strict';
  const FS = window.FaustianShell;
  if (!FS) { return; }
  const { el } = FS;
  const tr = (document.documentElement.lang || 'tr').toLowerCase().startsWith('tr');
  const W = tr
    ? {
        title: 'Bekleyenler', queue: 'Kuyruk', list: 'Bekleyen kararlar', detail: 'Seçili istek', group: 'İzin ve soru',
        meta: (n, oldest) => `${n} karar bekliyor · en eskisi ${oldest}`, nothing: 'Bekleyen karar yok',
        none: 'Her şey yolunda',
        noneHelp: 'Seni bekleyen izin ya da soru yok. Bir ajan bir şey isterse burada ve sohbetinde aynı anda görünür.',
        back: 'Ajanlara dön',
        once: 'Bir kez izin ver', always: 'Hep izin ver', alwaysCmd: 'Bu komuta hep izin ver', reject: 'Reddet', ask: 'Sor', open: 'Sohbeti aç',
        notYet: 'Hub bunu şimdilik desteklemiyor',
        writing: 'Yazılıyor…', refused: (why) => `Gönderilemedi: ${why}`,
        also: 'Bu kart sohbette de açık; hangisinden cevaplarsan öbürü kapanır.',
        kinds: { execute: 'Komut çalıştırmak istiyor', edit: 'Dosya yazmak istiyor', delete: 'Dosya silmek istiyor', move: 'Dosya taşımak istiyor', fetch: 'Ağa çıkmak istiyor' },
        keys: 'Kuyruk kısayolları', move: 'gezin', onceK: 'bir kez', rejectK: 'reddet', openK: 'sohbeti aç',
        now: 'şimdi', min: (n) => `${n} dk`, hour: (n) => `${n} sa`, day: (n) => `${n} g`,
        home: 'Ev klasörü', asks: 'izin istiyor',
        question: 'Bir soru soruyor', yes: 'Evet', no: 'Hayır', write: 'Cevap yaz…', send: 'Gönder',
        yesK: 'evet', noK: 'hayır', tooLong: 'En çok 4000 karakter',
      }
    : {
        title: 'Waiting on you', queue: 'Queue', list: 'Pending decisions', detail: 'Selected request', group: 'Permissions and questions',
        meta: (n, oldest) => `${n} decision${n === 1 ? '' : 's'} waiting · oldest ${oldest}`, nothing: 'Nothing waiting',
        none: 'All clear',
        noneHelp: 'No permission or question is waiting. If an agent needs something it shows here and in its chat at once.',
        back: 'Back to agents',
        once: 'Allow once', always: 'Always allow', alwaysCmd: 'Always allow this command', reject: 'Deny', ask: 'Ask', open: 'Open chat',
        notYet: 'The hub does not support this yet',
        writing: 'Sending…', refused: (why) => `Not sent: ${why}`,
        also: 'This card is open in the chat too; answering either closes the other.',
        kinds: { execute: 'Wants to run a command', edit: 'Wants to write a file', delete: 'Wants to delete a file', move: 'Wants to move a file', fetch: 'Wants network access' },
        keys: 'Queue shortcuts', move: 'move', onceK: 'once', rejectK: 'deny', openK: 'open chat',
        now: 'now', min: (n) => `${n} min`, hour: (n) => `${n} h`, day: (n) => `${n} d`,
        home: 'Home folder', asks: 'asks for permission',
        question: 'Asks a question', yes: 'Yes', no: 'No', write: 'Write an answer…', send: 'Send',
        yesK: 'yes', noK: 'no', tooLong: 'At most 4000 characters',
      };
  /** The longest answer sent (v2's page: `m.text.length <= 4000`). */
  const ANSWER_MAX = 4000;

  /** The picked row (its key, `keyOf`); the first when it is gone. */
  let sel = null;
  /** The answers being written to items' questions, by their row's key, kept while drawn again. */
  const drafts = new Map();
  /** Where the picked one was in the list: a question answered and gone, the next one is picked. */
  let at = 0;

  const ago = (ms) => {
    const m = Math.floor(Math.max(0, Date.now() - (Number(ms) || Date.now())) / 60000);
    if (m < 1) { return W.now; }
    if (m < 60) { return W.min(m); }
    if (m < 60 * 24) { return W.hour(Math.floor(m / 60)); }
    return W.day(Math.floor(m / 1440));
  };
  const optionOf = (q, kinds) => (q.options || []).find((o) => kinds.includes(o.kind)) || null;
  const kbd = (k) => { const e = el('kbd', 'fa-wq-k', k); e.setAttribute('aria-hidden', 'true'); return e; };
  const isQuestion = (q) => !!q && q.kind === 'question';
  /** A row's key: a permission's item id, an item's question `q:<project>:<item>`. */
  const keyOf = (q) => (isQuestion(q) ? `q:${q.project}:${q.item}` : q.item);
  /** What the agent wants, in design/'s words by the tool's kind; the tool's own title else. */
  const wants = (q) => (isQuestion(q) ? W.question : W.kinds[q.toolKind] || q.title || W.asks);
  const idOf = (q) => `fa-wq-${String(keyOf(q)).replace(/[^A-Za-z0-9_-]/g, '_')}`;
  /** An answer that may be sent: not empty, not too long. */
  const sendable = (text) => !!text.trim() && text.length <= ANSWER_MAX;

  function screen(list, post) {
    const qs = Array.isArray(list) ? list : [];
    const active = document.activeElement;
    const inList = !!(active && active.closest && active.closest('.fa-wq-lb'));
    const onKey = active && active.closest && active.closest('.fa-wq') ? active.dataset.k : null;
    let i = qs.findIndex((q) => keyOf(q) === sel);
    if (i < 0) { i = Math.min(at, qs.length - 1); }
    const q = i >= 0 ? qs[i] : null;
    sel = q ? keyOf(q) : null;
    at = Math.max(0, i);
    // An answer whose question is gone goes with it.
    for (const k of [...drafts.keys()]) { if (!qs.some((x) => keyOf(x) === k)) { drafts.delete(k); } }
    // The answer box keeps its caret when drawn again.
    const caret = active && active.classList && active.classList.contains('fa-wq-in') ? [active.selectionStart, active.selectionEnd] : null;

    const root = el('section', 'panel fa-wq');
    root.setAttribute('aria-label', W.title);
    const bar = el('div', 'fa-wq-bar');
    bar.append(el('h1', null, W.title));
    bar.append(el('span', 'fa-wq-meta', qs.length ? W.meta(qs.length, ago(qs[0].askedAt)) : W.nothing));
    root.append(bar);
    if (!q) {
      const none = el('div', 'fa-wq-none');
      const back = el('button', 'fa-wq-btn');
      back.type = 'button';
      back.dataset.k = 'back';
      back.textContent = W.back;
      back.addEventListener('click', () => post({ op: 'route', route: 'chat' }));
      none.append(el('p', 'nm', W.none), el('p', 'hl', W.noneHelp), back);
      root.append(none);
      return root;
    }
    const decide = (x, kinds) => {
      const o = optionOf(x, kinds);
      if (!o || x.writing) { return; }
      post({ op: 'pendingDecide', chat: x.chat, item: x.item, option: o.id });
    };
    const answer = (x, text) => {
      if (!isQuestion(x) || x.writing || !sendable(text)) { return; }
      post({ op: 'pendingAnswer', project: x.project, item: x.item, text });
    };
    const openChat = (x) => { if (x && x.chat) { post({ op: 'show', chat: x.chat }); } };
    const pick = (n) => {
      if (!qs.length) { return; }
      const to = Math.max(0, Math.min(qs.length - 1, n));
      sel = keyOf(qs[to]);
      at = to;
      FS.redraw();
    };

    const body = el('div', 'fa-wq-body');
    const side = el('section', 'fa-wq-list');
    side.setAttribute('aria-label', W.queue);
    const lb = el('div', 'fa-wq-lb');
    lb.setAttribute('role', 'listbox');
    lb.setAttribute('aria-label', W.list);
    lb.tabIndex = 0;
    lb.setAttribute('aria-activedescendant', idOf(q));
    const grp = el('div', 'fa-wq-grp');
    grp.setAttribute('role', 'group');
    grp.setAttribute('aria-labelledby', 'fa-wq-g1');
    const gh = el('div', 'fa-wq-gh', `${W.group} · ${qs.length}`);
    gh.id = 'fa-wq-g1';
    grp.append(gh);
    lb.append(grp);
    qs.forEach((x, n) => {
      const on = keyOf(x) === sel;
      const it = el('div', `fa-wq-it${on ? ' on' : ''}${x.writing ? ' writing' : ''}`);
      it.id = idOf(x);
      it.setAttribute('role', 'option');
      it.setAttribute('aria-selected', on ? 'true' : 'false');
      const av = el('span', 'fa-wq-av', FS.initials ? FS.initials(x.name || '') : String(x.name || '?').slice(0, 2));
      av.setAttribute('aria-hidden', 'true');
      const sub = (isQuestion(x) ? [x.name, x.title ? `▣ ${x.title}` : ''] : [x.name, x.detail || x.title]).filter(Boolean).join(' · ');
      it.append(av, el('span', 'tt', wants(x)), el('span', 'when', x.askedAt == null ? '' : ago(x.askedAt)), el('span', 'sub', sub));
      it.addEventListener('click', () => { pick(n); lb.focus(); });
      grp.append(it);
    });
    const foot = el('div', 'fa-wq-foot');
    foot.setAttribute('role', 'note');
    foot.setAttribute('aria-label', W.keys);
    const hint = (keys, word) => { const h = el('span'); keys.forEach((k) => h.append(kbd(k))); h.append(document.createTextNode(` ${word}`)); return h; };
    const asking = isQuestion(q);
    foot.append(hint(['J', 'K'], W.move), hint(['Y'], asking ? W.yesK : W.onceK), hint(['N'], asking ? W.noK : W.rejectK), hint(['↵'], W.openK));
    side.append(lb, foot);

    const det = el('section', 'fa-wq-det');
    det.setAttribute('aria-label', W.detail);
    const head = el('div', 'fa-wq-head');
    const who = el('div', 'fa-wq-who');
    who.append(el('h2', 'ell', q.name || q.chat || q.projectTitle || ''), el('span', 'fa-wq-path ell', (asking ? q.projectTitle : q.project) || W.home));
    const go = el('button', 'fa-wq-btn ghost');
    go.type = 'button';
    go.dataset.k = 'open';
    go.append(document.createTextNode(W.open), kbd('↵'));
    go.disabled = !q.chat;
    go.addEventListener('click', () => openChat(q));
    head.append(who, go);
    const card = el('div', 'fa-wq-card');
    card.setAttribute('role', 'group');
    card.setAttribute('aria-label', wants(q));
    card.append(el('div', 'fa-wq-what', wants(q)));
    if (asking) {
      // The item's question: its title, the question as asked (its lines kept), and its answers.
      if (q.title) { card.append(el('div', 'fa-wq-why', `▣ ${q.title}`)); }
      card.append(el('p', 'fa-wq-q', q.text || ''));
      const key = keyOf(q);
      const acts = el('div', 'fa-wq-acts');
      const word = (k, text, cls) => {
        const b = el('button', `fa-wq-btn ${cls}`);
        b.type = 'button';
        b.dataset.k = k;
        b.append(document.createTextNode(text), kbd(k.toUpperCase()));
        b.disabled = !!q.writing;
        b.addEventListener('click', () => answer(q, text));
        return b;
      };
      acts.append(word('y', W.yes, 'primary'), word('n', W.no, 'ghost'));
      const form = el('div', 'fa-wq-form');
      const box = el('textarea', 'fa-wq-in');
      box.dataset.k = 'write';
      box.rows = 3;
      box.placeholder = W.write;
      box.setAttribute('aria-label', W.write);
      box.value = drafts.get(key) || '';
      box.disabled = !!q.writing;
      const send = el('button', 'fa-wq-btn');
      send.type = 'button';
      send.dataset.k = 'send';
      send.append(document.createTextNode(W.send), kbd(/Mac/.test(navigator.platform) ? '⌘↵' : 'Ctrl↵'));
      const long = el('span', 'fa-wq-long', '');
      // Measured as it is sent, trimmed: the button and ⌘↵ go by one rule.
      const fit = () => {
        const text = box.value.trim();
        send.disabled = !!q.writing || !sendable(text);
        long.textContent = text.length > ANSWER_MAX ? W.tooLong : '';
      };
      fit();
      box.addEventListener('input', () => { drafts.set(key, box.value); fit(); });
      box.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) { e.preventDefault(); answer(q, box.value.trim()); }
      });
      send.addEventListener('click', () => answer(q, box.value.trim()));
      const row = el('div', 'fa-wq-send');
      row.append(long, send);
      form.append(box, row);
      card.append(acts, form);
      const note = el('p', `fa-wq-note${q.error ? ' err' : ''}`);
      note.setAttribute('role', q.error ? 'alert' : 'status');
      note.textContent = q.error ? W.refused(q.error) : q.writing ? W.writing : '';
      card.append(note);
      det.append(head, card);
    } else {
      if (q.title && q.title !== wants(q)) { card.append(el('div', 'fa-wq-why', q.title)); }
      if (q.detail) { card.append(el('pre', 'fa-wq-cmd', q.detail)); }
      const acts = el('div', 'fa-wq-acts');
      const act = (k, text, cls, kinds, off) => {
        const b = el('button', `fa-wq-btn ${cls}`);
        b.type = 'button';
        b.dataset.k = k;
        b.append(document.createTextNode(text), kbd(k.toUpperCase()));
        if (off) {
          b.disabled = true;
          b.title = W.notYet;
        } else {
          b.disabled = !!q.writing || !optionOf(q, kinds);
          b.addEventListener('click', () => decide(q, kinds));
        }
        return b;
      };
      // A hub card's (`code`: reach_ask, more_items) answers say what they do in their own words
      // ("1 saat izin ver"), as on the chat's card; an agent's question, design/'s.
      const said = (kinds, words) => (q.code && (optionOf(q, kinds) || {}).name) || words;
      acts.append(act('y', said(['allow_once'], W.once), 'primary', ['allow_once']), act('a', q.toolKind === 'execute' ? W.alwaysCmd : W.always, '', [], true),
        act('n', said(['reject_once', 'reject_always'], W.reject), 'ghost', ['reject_once', 'reject_always']), act('s', W.ask, 'ghost', [], true));
      card.append(acts);
      const note = el('p', `fa-wq-note${q.error ? ' err' : ''}`);
      note.setAttribute('role', q.error ? 'alert' : 'status');
      note.textContent = q.error ? W.refused(q.error) : q.writing ? W.writing : '';
      card.append(note);
      det.append(head, card, el('p', 'fa-wq-also', W.also));
    }
    body.append(side, det);
    root.append(body);

    // The keys, from the list or the card; never from a text box, nor with ⌘ / Ctrl / Alt.
    root.addEventListener('keydown', (e) => {
      if (e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey) { return; }
      if (/^(INPUT|TEXTAREA|SELECT)$/.test((e.target || {}).tagName || '') || (e.target && e.target.isContentEditable)) { return; }
      const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
      const now = qs.findIndex((x) => keyOf(x) === sel);
      const x = qs[now];
      if (k === 'j' || k === 'ArrowDown') { e.preventDefault(); pick(now + 1); }
      else if (k === 'k' || k === 'ArrowUp') { e.preventDefault(); pick(now - 1); }
      else if (k === 'y') { e.preventDefault(); if (isQuestion(x)) { answer(x, W.yes); } else { decide(x, ['allow_once']); } }
      else if (k === 'n') { e.preventDefault(); if (isQuestion(x)) { answer(x, W.no); } else { decide(x, ['reject_once', 'reject_always']); } }
      else if (k === 'Enter' && e.target === lb) { e.preventDefault(); openChat(qs[now]); }
    });

    // Drawn again, the keyboard stays where it was: on the list, or on the same button.
    if (inList || onKey) {
      setTimeout(() => {
        const back = onKey ? root.querySelector(`[data-k="${CSS.escape(onKey)}"]`) : null;
        const to = back && !back.disabled ? back : lb;
        if (root.isConnected) {
          to.focus();
          if (caret && to.classList.contains('fa-wq-in')) { to.setSelectionRange(caret[0], caret[1]); }
        }
      }, 0);
    }
    return root;
  }

  /** The keyboard to the list (⌘I opened it), else to the page's title. */
  function focus() {
    const to = document.querySelector('#root .fa-wq .fa-wq-lb') || document.querySelector('#root .fa-wq h1');
    if (to) {
      if (!to.hasAttribute('tabindex')) { to.tabIndex = -1; }
      to.focus();
    }
  }

  /** What the page draws from besides the pane's list: it is drawn again when this changes. */
  function key() { return JSON.stringify([sel, at]); }

  window.FaustianPending = { screen, key, focus };
})();
