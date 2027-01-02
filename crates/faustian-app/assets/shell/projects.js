// The projects view (design/app/screens/projeler.js) beside the rail: the phases and views on the
// left, the work items in a table, the picked one's details on the right. The data is the shell
// pane's `areaData.projects`: `list` (the hub's `project.list`), `pick`, `snap` (its
// `project.snapshot`: the items flat, each with its parent and order), `error`, `writing` (the
// item whose status is being written or whose agent is starting), `note` (why the last one was
// refused) and `accounts` (each one's id, label and whether it is signed in). The detail's
// buttons change the picked item's status (`itemStatus`) or start its agent ("Ajan başlat",
// `itemStart`: the hub's `item.start` makes its worktree and branch, starts the agent there and
// marks it running; its chat is shown); "Sohbete git" (on a running item) or "Sürdür" (on
// another) shows the chat that worked on it last (`itemContinue`: the hub's `item.continue`
// opens it again when closed, or starts a new one taking its session up).
// The item's title, description and acceptance criteria are written in the detail too
// (`itemEdit`: the hub's `item.edit`), each by its pencil or a click on it; so are the agent
// settings it starts with ("Ajan ayarları": `itemSet`, the hub's `item.set`).
// The bar's "Değişiklikleri işle" commits the project's own files (`projectCommit`: the hub's
// `project.commit`, v2's "Proje Değişikliklerini İşle"), never anything else of the user's.
// Its "Projeyi kaldır" asks first, then takes the project off the list (`projectRemove`: the
// hub's `project.forget`), or deletes its items and their records too when "Dosyaları da sil"
// is ticked (`project.delete`); the code in its folder is never touched. What it came to is
// said under the bar (`removeNote`).
// Nothing else here changes an item.
// Everything is built with el()/textContent.
(function () {
  'use strict';
  const FS = window.FaustianShell;
  if (!FS) { return; }
  const { el, svg } = FS;

  const ICONS = {
    board: [['rect', { x: 3, y: 4, width: 18, height: 16, rx: 2 }], ['line', { x1: 9, y1: 4, x2: 9, y2: 20 }], ['line', { x1: 15, y1: 4, x2: 15, y2: 20 }]],
    box: [['path', { d: 'M21 8l-9-5-9 5 9 5 9-5z' }], ['path', { d: 'M3 8v8l9 5 9-5V8' }], ['line', { x1: 12, y1: 13, x2: 12, y2: 21 }]],
    diff: [['path', { d: 'M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z' }], ['line', { x1: 9, y1: 13, x2: 15, y2: 13 }], ['line', { x1: 12, y1: 10, x2: 12, y2: 16 }]],
    spark: [['path', { d: 'M12 3c.6 4.6 3.4 7.4 8 8-4.6.6-7.4 3.4-8 8-.6-4.6-3.4-7.4-8-8 4.6-.6 7.4-3.4 8-8z' }]],
    user: [['circle', { cx: 12, cy: 8, r: 4 }], ['path', { d: 'M4 21c0-4 3.6-7 8-7s8 3 8 7' }]],
    folder: [['path', { d: 'M3 6a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z' }]],
    link: [['path', { d: 'M10 13a5 5 0 0 0 7 0l3-3a5 5 0 0 0-7-7l-1 1' }], ['path', { d: 'M14 11a5 5 0 0 0-7 0l-3 3a5 5 0 0 0 7 7l1-1' }]],
    check: [['polyline', { points: '5 12 10 17 19 7' }]],
    checks: [['polyline', { points: '2 12 7 17 16 7' }], ['polyline', { points: '10 15 12 17 21 7' }]],
    refresh: [['path', { d: 'M20 11a8 8 0 0 0-14.9-3.5L3 10' }], ['polyline', { points: '3 4 3 10 9 10' }], ['path', { d: 'M4 13a8 8 0 0 0 14.9 3.5L21 14' }], ['polyline', { points: '21 20 21 14 15 14' }]],
    x: [['line', { x1: 6, y1: 6, x2: 18, y2: 18 }], ['line', { x1: 18, y1: 6, x2: 6, y2: 18 }]],
    // Lucide's pencil (ISC).
    plus: [['line', { x1: 12, y1: 5, x2: 12, y2: 19 }], ['line', { x1: 5, y1: 12, x2: 19, y2: 12 }]],
    pencil: [['path', { d: 'M17 3a2.85 2.83 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5Z' }], ['path', { d: 'm15 5 4 4' }]],
    alert: [['path', { d: 'M12 3l10 18H2z' }], ['line', { x1: 12, y1: 10, x2: 12, y2: 14 }], ['line', { x1: 12, y1: 17.5, x2: 12, y2: 17.6 }]],
    pr: [['circle', { cx: 6, cy: 6, r: 2.5 }], ['circle', { cx: 6, cy: 18, r: 2.5 }], ['circle', { cx: 18, cy: 18, r: 2.5 }], ['line', { x1: 6, y1: 8.5, x2: 6, y2: 15.5 }], ['path', { d: 'M18 15.5V9a3 3 0 0 0-3-3h-4' }], ['polyline', { points: '13 3.5 10.5 6 13 8.5' }]],
    // Lucide's message-square (ISC): a chat.
    chat: [['path', { d: 'M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z' }]],
    // Lucide's trash-2 (ISC).
    trash: [['path', { d: 'M3 6h18' }], ['path', { d: 'M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6' }], ['path', { d: 'M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2' }], ['line', { x1: 10, y1: 11, x2: 10, y2: 17 }], ['line', { x1: 14, y1: 11, x2: 14, y2: 17 }]],
    branch: [['line', { x1: 6, y1: 3, x2: 6, y2: 15 }], ['circle', { cx: 18, cy: 6, r: 3 }], ['circle', { cx: 6, cy: 18, r: 3 }], ['path', { d: 'M18 9a9 9 0 0 1-9 9' }]],
  };
  const icon = (name, size) => {
    const s = svg('svg', { width: size || 14, height: size || 14, viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.8, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }, ICONS[name].map(([t, a]) => svg(t, a)));
    s.setAttribute('aria-hidden', 'true');
    return s;
  };

  // The seven statuses (and an item that could not be read): the pill's tone, icon and words.
  const STATUS = {
    todo: ['idle', null, 'Yapılacak'],
    running: ['run', null, 'Çalışıyor'],
    toReview: ['wait', 'diff', 'İncelemede'],
    done: ['done', 'check', 'Bitti'],
    accepted: ['done', 'checks', 'Kabul edildi'],
    reopened: ['halt', 'refresh', 'Yeniden açıldı'],
    dropped: ['idle', 'x', 'Bırakıldı'],
    bad: ['err', 'alert', 'Okunamadı'],
  };
  const statusOf = (it) => (it.error ? 'bad' : STATUS[it.status] ? it.status : 'todo');
  const pill = (s) => {
    const [tone, ic, words] = STATUS[s];
    const p = el('span', `fa-st ${tone}`);
    p.append(ic ? icon(ic, 12) : el('span', `dot ${tone === 'run' ? 'run' : 'idle'}`), document.createTextNode(words));
    return p;
  };

  /** The page's own choices: the view in the tree and the item picked, per project. */
  let view = 'all';
  let picked = null;
  let shownProject = null;
  /** The detail's question open: `{item, to}` ("Yeniden aç" asks what must change, "Bırak" why). */
  let asking = null;
  let reason = '';
  /** The item's part being written in the detail (`item.edit`): {item, field: 'title' |
   * 'description' | 'criteria' | 'flags' | 'blockedBy', value (the ids ticked, for
   * 'blockedBy'), sent: '' | 'posted' | 'writing'}. It stays open with its
   * text until the hub wrote it; refused, it is open again with the hub's words. */
  let editing = null;
  /** An item being added (`items.create`): {parent, where: 'list' (the bar's "Yeni madde") |
   * 'detail' (the item's "Alt iş ekle"), value, sent: '' | 'posted' | 'writing'}. */
  let adding = null;
  /** The item whose "Sil" is asked about: {item, sent: '' | 'posted' | 'writing'}. */
  let deleting = null;
  /** The item being moved ("Şunun altına taşı…"): {item, to (the parent ticked), sent}. */
  let moving = null;
  /** The item made last that the page has picked (`made`, from the pane). */
  let madeSeen = null;
  /** The drafts under an item being taken or asked about (v2's "Planı kabul et", "Taslakları
   * sil"): {item, ask (the question "… silinsin mi?" open), sent: '' | 'posted' | 'writing'}. */
  let planning = null;
  /** "Yeni proje" open (v2's questions, `project.create`): {title, goal, base, personal,
   * sent: '' | 'posted', answers (the pane's `createAnswers` when it was sent)}; its folder
   * is the pane's (`newFolder`, "Klasör seç…"). */
  let making = null;
  /** The account "Ajan başlat" starts with, per item ('' : the one the item used last). */
  const startWith = new Map();
  /** A planner or a reviewer being started on an item (v2's "Bir ajanla planla" / "Parçala",
   * "Bir ajana incelet"): {item, where: 'list' (the goal's or the phase's in view, over the
   * list) | 'detail', review, account (picked), may (the reviewer may accept or reopen),
   * sent: '' | 'posted', answers (the pane's `startAnswers` when it was sent)}. */
  let helping = null;
  /** The item whose drafts are compared with their version before (v2's "önceki sürümle
   * karşılaştır"); the versions asked of the pane, once per project and item; and the marks of
   * the drafts over the list (v2's YENİ, TAŞINDI, DEĞİŞTİ, "+N ÖLÇÜT"), by title in lower case. */
  let comparing = null;
  const versionsAsked = new Set();
  let rowMarks = {};
  const markWord = (m) => (m === 'new' ? 'YENİ' : m === 'moved' ? 'TAŞINDI' : m === 'changed' ? 'DEĞİŞTİ' : `${m} ÖLÇÜT`);

  /** The items in the tree's order: the goal's children are the phases, each followed by what is under it. */
  function shape(snap) {
    const items = Array.isArray(snap.items) ? snap.items : [];
    const good = items.filter((it) => !it.error);
    const byId = new Map(good.map((it) => [it.id, it]));
    const kids = new Map();
    for (const it of good) {
      const p = it.parent || '';
      if (!kids.has(p)) { kids.set(p, []); }
      kids.get(p).push(it);
    }
    const ord = (a, b) => String(a.order || '').localeCompare(String(b.order || '')) || String(a.number || '').localeCompare(String(b.number || ''), undefined, { numeric: true });
    for (const list of kids.values()) { list.sort(ord); }
    const rootId = snap.rootId && byId.has(snap.rootId) ? snap.rootId : '';
    const under = (id) => { const out = []; const walk = (p) => { for (const k of kids.get(p) || []) { out.push(k); walk(k.id); } }; walk(id); return out; };
    const phases = [];
    const loose = [];
    for (const top of kids.get(rootId) || []) {
      if (top.id === rootId) { continue; }
      const rows = under(top.id);
      if (rows.length) { phases.push({ item: top, rows }); } else { loose.push(top); }
    }
    // An item whose parent is not there is listed all the same, with the loose ones.
    for (const it of good) { if (it.id !== rootId && it.parent && it.parent !== rootId && !byId.has(it.parent)) { loose.push(it); } }
    const bad = items.filter((it) => it.error);
    return { byId, phases, loose, bad, rootId, need: snap.config && snap.config.depsNeed === 'done' ? 'done' : 'accepted' };
  }

  /** A worker row whose chat was closed when its item was done and is not open again (v2's
   * `chatClosed`: `closed` written, no `live` from the hub). */
  const shut = (c) => !!(c && c.closed && !c.live);
  /** The chat at work on the item (its worker, not ended), else the owner the item names. A
   * chat closed when its item was done is named, but not at work (`closed`). */
  const worker = (it) => {
    const chats = (it.runtime && Array.isArray(it.runtime.chats)) ? it.runtime.chats : [];
    const c = chats.filter((x) => x && x.role === 'worker' && !x.ended).pop();
    return c ? { name: c.nickname || c.account || '', live: !shut(c), closed: shut(c), chat: typeof c.chat === 'string' ? c.chat : '' } : it.owner ? { name: it.owner, live: false } : null;
  };
  /** The chat that worked on the item last (its worker row started last, ended or not), as
   * `item.continue` picks it: one to continue. */
  const lastWorker = (it) => {
    const chats = (it.runtime && Array.isArray(it.runtime.chats)) ? it.runtime.chats : [];
    // As the hub compares them: two strings (v2's ISO times) as strings, else as numbers.
    const later = (x, y) => (typeof x === 'string' && typeof y === 'string' ? x >= y : (Number(x) || 0) >= (Number(y) || 0));
    return chats.filter((x) => x && x.role === 'worker').reduce((a, c) => (!a || later(c.started, a.started) ? c : a), null);
  };
  const waitsFor = (it, sh) => (it.blockedBy || []).filter((id) => { const d = sh.byId.get(id); return !d || !(d.status === 'accepted' || (sh.need === 'done' && d.status === 'done')); });
  const criteria = (it) => { const c = Array.isArray(it.criteria) ? it.criteria : []; return [c.filter((x) => x && x.done).length, c.length]; };
  /** The item's chat closed when it was done, and not open again: "sohbet kapandı" (v2's mark,
   * on the chat that worked on it last, the one Sürdür opens). */
  const chatClosed = (it) => shut(lastWorker(it));
  /** How many of the item's sub-items are done (the hub's `progress`: the complete ones of those
   * not dropped nor drafts), as [done, total]; null with none. */
  const subItems = (it) => {
    const p = it && it.progress;
    const n = p && Number.isInteger(p.total) ? p.total : 0;
    return n > 0 ? [Number.isInteger(p.done) ? p.done : 0, n] : null;
  };
  /** design/'s sub-item progress: five blocks (as the hub's "3/5 ▰▰▰▱▱") and the words, never
   * the criteria's thin bar; green when all are done. */
  function progress(d, n) {
    const out = el('span', 'fa-pj-prog');
    const segs = el('span', `fa-pj-segs${d === n ? ' ok' : ''}`);
    segs.setAttribute('aria-hidden', 'true');
    const on = Math.round((d / n) * 5);
    for (let i = 0; i < 5; i++) { segs.append(el('i', i < on ? 'on' : '')); }
    out.append(segs, el('span', 'num', `${d}/${n}`), el('span', null, 'alt madde'));
    return out;
  }
  /** design/'s mark of a chat closed when its item was done. */
  function closedMark(lead) {
    const m = el('span', 'fa-pj-closed');
    if (lead) { m.append(document.createTextNode('· ')); }
    m.append(icon('chat', 11), document.createTextNode('sohbet kapandı'));
    return m;
  }
  // An unreadable item's file, from the project's folder on (the hub gives its whole path).
  const shortFile = (f) => { const s = String(f || '').replace(/\\/g, '/'); const i = s.lastIndexOf('/.faustian/project/'); return i >= 0 ? s.slice(i + '/.faustian/project/'.length) : s; };
  /** Where an item that could not be read went wrong: its file from the project's folder on (the
   * hub's `path`, else its `file` cut there) and the line, as design/ says it ("items/x.md · satır 7"). */
  const whereBad = (it) => {
    const f = (typeof it.path === 'string' && it.path) || shortFile(it.file) || it.id;
    return Number.isInteger(it.line) && it.line > 0 ? `${f} · satır ${it.line}` : f;
  };
  /** Why, in the page's words from the hub's `code` and `args`; a code not known here: the hub's `error`. */
  const whyBad = (it) => {
    const a = it.args && typeof it.args === 'object' ? it.args : {};
    const q = (v) => `"${String(v == null ? '' : v)}"`;
    switch (it.code) {
      case 'no_front_matter': return 'Dosyanın başında üst bilgi yok: ilk satır --- olmalı.';
      case 'not_closed': return 'Üst bilgi kapanmamış: ikinci --- satırı yok.';
      case 'nested': return 'İç içe ya da birden çok satırlık değerler okunmuyor; her alan tek satırda "ad: değer" olmalı.';
      case 'bad_line': return `Bu satır okunamadı: ${q(a.text)}. Her alan "ad: değer" biçiminde olmalı.`;
      case 'given_twice': return `${q(a.key)} alanı iki kez verilmiş.`;
      case 'yaml_not_read': return `Bu YAML okunmuyor: ${q(a.text)}.`;
      case 'list_not_closed': return `${q(a.key)} alanındaki liste kapanmamış: "]" eksik.`;
      case 'unexpected_text': return `Beklenmeyen yazı: ${q(a.text)}.`;
      case 'unclosed_quote': return 'Bir tırnak kapanmamış.';
      case 'bad_quote': return 'Tırnak içindeki değer okunamadı.';
      case 'id_not_file_name': return `Kimliği ${q(a.id)}, dosyanın adıyla aynı değil.`;
      case 'unknown_status': return `Bilinmeyen durum ${q(a.status)}.${Array.isArray(a.valid) && a.valid.length ? ` Olabilecekler: ${a.valid.join(', ')}.` : ''}`;
      default: return it.error || '';
    }
  };
  const prNumber = (url) => { const m = /\/pull\/(\d+)/.exec(url || '') || /\/merge_requests\/(\d+)/.exec(url || ''); return m ? `#${m[1]}` : url ? 'PR' : ''; };
  const VIEWS = [
    ['review', 'diff', 'İncelemem gereken', (it) => it.status === 'toReview'],
    ['agent', 'spark', 'Ajanda olan', (it) => !!(worker(it) && worker(it).live) || it.status === 'running'],
    ['unassigned', 'user', 'Atanmamış', (it) => !worker(it) && !['done', 'accepted', 'dropped'].includes(it.status)],
  ];

  function tree(sh, all) {
    const nav = el('nav', 'fa-pj-tree');
    nav.setAttribute('aria-label', 'Proje ağacı');
    const row = (key, iconName, label, count) => {
      const b = el('button', 'fa-pj-row');
      b.type = 'button';
      b.dataset.view = key;
      if (view === key) { b.setAttribute('aria-current', 'true'); }
      b.append(icon(iconName, 15), el('span', 'ell', label), el('span', 'end', String(count)));
      b.addEventListener('click', () => { view = key; FS.redraw(); });
      return b;
    };
    nav.append(el('div', 'fa-pj-label', 'Aşamalar'), row('all', 'board', 'Hepsi', all.length));
    for (const ph of sh.phases) { nav.append(row(`phase:${ph.item.id}`, 'box', ph.item.title || ph.item.id, ph.rows.length)); }
    nav.append(el('div', 'fa-pj-label', 'Görünümler'));
    for (const [key, ic, label, test] of VIEWS) { nav.append(row(key, ic, label, all.filter((it) => !it.error && test(it)).length)); }
    nav.append(el('div', 'grow'));
    const foot = el('div', 'fa-pj-foot');
    foot.append(icon('folder', 12), el('span', 'mono', '.faustian/project'));
    nav.append(foot);
    return nav;
  }

  function itemRow(it, sh, sel) {
    const s = statusOf(it);
    const tr = el('tr', sel ? 'sel' : '');
    tr.dataset.item = it.id;
    if (sel) { tr.setAttribute('aria-selected', 'true'); }
    const ttl = el('td', 'ttl');
    const name = el('button', `ell nm${s === 'dropped' ? ' strike' : ''}`, it.error ? it.id : (it.title || it.id));
    name.type = 'button';
    // The whole row picks the item (65zm7t), not only its name: a click on its empty room, its
    // second line or a cell does too. Its name stays the button the keyboard reaches (Enter and
    // Space click it, and the click comes up here). A click on another button or a link in the
    // row is that one's; one that ends a text selection picks nothing.
    tr.addEventListener('click', (e) => {
      const at = e.target instanceof Element ? e.target.closest('button, a, input, textarea, select, [role=button]') : null;
      if (at && at !== name) { return; }
      const chosen = window.getSelection ? String(window.getSelection() || '') : '';
      if (chosen && e.detail > 0) { return; }
      if (picked !== it.id) { asking = null; if (editing && !editing.sent) { editing = null; } }
      picked = it.id;
      FS.redraw();
    });
    const sub = el('span', 'fa-pj-sub');
    sub.append(el('span', 'mono', it.error ? whereBad(it) : it.id));
    if (it.error) { sub.append(el('span', 'ell err', whyBad(it))); }
    else {
      const w = worker(it);
      sub.append(el('span', 'ell', w ? w.name : 'Atanmadı'));
      if (chatClosed(it)) { sub.append(closedMark(true)); }
      const kids = subItems(it);
      if (kids) { sub.append(progress(kids[0], kids[1])); }
      const waits = waitsFor(it, sh).length;
      if (waits) { const n = el('span', 'nowrap'); n.append(document.createTextNode('·'), icon('link', 11), document.createTextNode(` ${waits} maddeyi bekliyor`)); sub.append(n); }
      if (it.draft) {
        sub.append(el('span', 'nowrap', '· taslak'));
        // What changed from the draft's version before (the list's plan).
        const m = rowMarks[String(it.title || '').trim().toLowerCase()];
        if (m) { sub.append(el('span', `fa-pj-pmark ${m === 'new' ? 'nw' : m === 'moved' ? 'mv' : m === 'changed' ? 'ch' : 'ad'}`, markWord(m))); }
      }
    }
    ttl.append(name, sub);
    const st = el('td');
    st.append(pill(s));
    const ac = el('td');
    const [d, n] = criteria(it);
    if (n && !it.error) {
      const a = el('span', 'fa-pj-acc');
      const m = el('span', `fa-bar${d === n ? ' ok' : ''}`);
      const i = el('i');
      i.style.width = `${Math.round((d / n) * 100)}%`;
      m.append(i);
      a.append(m, el('span', 'num', `${d}/${n}`));
      ac.append(a);
    } else { ac.append(el('span', 'tx3', '—')); }
    const pr = el('td');
    const num = prNumber(it.pr);
    if (num) { const p = el('span', 'fa-pj-pr'); p.title = it.pr; p.append(icon('pr', 12), document.createTextNode(num)); pr.append(p); } else { pr.append(el('span', 'tx3', '—')); }
    tr.append(ttl, st, ac, pr);
    return tr;
  }

  function table(groups, sh, selId) {
    const t = el('table', 'fa-pj-tbl');
    t.setAttribute('aria-label', 'İş maddeleri');
    const cg = el('colgroup');
    for (const k of ['c-ttl', 'c-st', 'c-acc', 'c-pr']) { cg.append(el('col', k)); }
    const head = el('thead');
    const hr = el('tr');
    for (const h of ['Madde', 'Durum', 'Ölçüt', 'PR']) { hr.append(el('th', null, h)); }
    head.append(hr);
    const body = el('tbody');
    for (const g of groups) {
      if (g.title) {
        const gr = el('tr', 'fa-pj-grp');
        const td = el('td');
        td.colSpan = 4;
        // A phase says how many of its sub-items are done beside its name.
        const kids = subItems(g.item);
        if (kids) { const w = el('span', 'fa-pj-grp-in'); w.append(el('span', 'ell', g.title), progress(kids[0], kids[1])); td.append(w); } else { td.textContent = g.title; }
        gr.append(td);
        body.append(gr);
      }
      for (const it of g.rows) { body.append(itemRow(it, sh, it.id === selId)); }
    }
    t.append(cg, head, body);
    return t;
  }

  const FIELDS = {
    title: { label: 'Başlık', edit: 'Başlığı düzenle', max: 200 },
    description: { label: 'Açıklama', edit: 'Açıklamayı düzenle', max: 50000, none: 'Henüz açıklama yok. Yazmak için tıkla.' },
    criteria: { label: 'Kabul ölçütleri', edit: 'Kabul ölçütlerini düzenle', max: 50 * 1001, none: 'Henüz ölçüt yok. Eklemek için tıkla, her satıra bir tane.' },
    // v2's words: "Etiketler" and its prompt; "Neyi Bekliyor…" and its question.
    flags: { label: 'Etiketler', edit: 'Etiketleri düzenle', max: 2000, none: 'Etiket ekle', help: 'Virgülle ayrılmış etiketler (örneğin risky, needs-design)' },
    blockedBy: { label: 'Neyi Bekliyor…', edit: 'Neyi Bekliyor…', none: 'Neyi Bekliyor…' },
  };
  const arr = (v) => (Array.isArray(v) ? v : []);
  /** What the editor starts with: the title, the description, the criteria one per line, the
   * flags with commas; for what it waits for, the ids it names. */
  const textOf = (it, field) => {
    if (field === 'criteria') { return arr(it.criteria).map((x) => x.text || '').join('\n'); }
    if (field === 'flags') { return arr(it.flags).join(', '); }
    if (field === 'blockedBy') { return arr(it.blockedBy).slice(); }
    return it[field] || '';
  };
  /** The editor's text as `item.edit` takes it: the criteria one per line, a criterion kept done
   * when its text is one that was done; the flags split at commas and spaces, as v2 does. */
  const fieldsOf = (it, field, value) => {
    if (field === 'flags') { return { flags: value.split(/[,\s]+/).filter(Boolean) }; }
    if (field === 'blockedBy') { return { blockedBy: value.slice() }; }
    if (field !== 'criteria') { return { [field]: field === 'title' ? value.trim() : value }; }
    const was = (Array.isArray(it.criteria) ? it.criteria : []).slice();
    const list = value.split('\n').map((x) => x.trim()).filter(Boolean).map((text) => {
      const at = was.findIndex((x) => x && x.text === text);
      const done = at >= 0 && !!was[at].done;
      if (at >= 0) { was.splice(at, 1); }
      return { text, done };
    });
    return { criteria: list };
  };
  /** Whether the part of `it` being written is done with: written (the hub answered and said
   * nothing), so the editor closes; refused, it stays open with its text. */
  const settle = (it, pj) => {
    if (!editing || editing.item !== it.id) { return; }
    if (editing.sent === 'posted' && pj.writing === it.id) { editing.sent = 'writing'; }
    if (editing.sent === 'writing' && pj.writing !== it.id) {
      if (pj.note && pj.note.item === it.id) { editing.sent = ''; } else { editing = null; }
    }
  };
  /** The items `it` may wait for, to tick (v2's "Neyi Bekliyor…"): the project's others but its
   * goal, in the list's order. One that waits for `it` already, itself or through others, cannot
   * be ticked (the hub would refuse the cycle). An id it names that the project has no longer is
   * said, not ticked: the hub would refuse it, so it is left out when saved. */
  function picks(it, sh, changed) {
    const set = el('fieldset', 'fa-pj-waits');
    set.append(el('legend', null, `${it.title || it.id} öncesinde hangi işler bitmeli?`));
    const after = new Set([it.id]);
    for (let grew = true; grew;) {
      grew = false;
      for (const x of sh.byId.values()) { if (!after.has(x.id) && arr(x.blockedBy).some((i) => after.has(i))) { after.add(x.id); grew = true; } }
    }
    const listed = [...sh.phases.flatMap((ph) => [ph.item, ...ph.rows]), ...sh.loose];
    const seen = new Set(listed.map((x) => x.id));
    const all = [...listed, ...[...sh.byId.values()].filter((x) => !seen.has(x.id))].filter((x) => !x.error && x.id !== it.id && x.id !== sh.rootId);
    const gone = [...new Set(arr(it.blockedBy).filter((i) => !sh.byId.has(i)))].map((i) => ({ id: i, gone: true }));
    const box = el('div', 'fa-pj-waitlist');
    for (const x of [...all, ...gone]) {
      const row = el('label', 'fa-pj-wait');
      const cb = el('input');
      cb.type = 'checkbox';
      cb.value = x.id;
      cb.checked = editing.value.includes(x.id);
      const loops = after.has(x.id);
      cb.disabled = !!editing.sent || (loops && !cb.checked) || !!x.gone;
      if (cb.disabled) { row.classList.add('off'); }
      cb.addEventListener('change', () => {
        editing.value = editing.value.filter((i) => i !== x.id).concat(cb.checked ? [x.id] : []);
        changed();
      });
      row.append(cb, el('span', 'mono meta', x.id), el('span', 'ell grow', x.gone ? '' : x.title || x.id));
      row.append(x.gone ? el('span', 'meta', 'Projede yok') : loops ? el('span', 'meta', 'Bunu bekliyor') : pill(statusOf(x)));
      if (loops) { row.title = 'Bu iş zaten bunu bekliyor; ikisi birbirini bekleyemez.'; }
      if (x.gone) { row.title = 'Bu iş projede yok; kaydedince bekledikleri arasından çıkar.'; }
      box.append(row);
    }
    if (!all.length && !gone.length) { box.append(el('span', 'meta', 'Projede bekleyebileceği başka bir iş yok.')); }
    set.append(box);
    return set;
  }
  /** A part of the item that can be written: shown with a pencil ("Başlığı düzenle"…) and opened
   * by a click on it too; or, while it is written, its editor (v2's "Kaydet" and "İptal"). */
  function editable(it, field, shown, pj, post, sh) {
    const f = FIELDS[field];
    const busy = !!pj.writing;
    if (editing && editing.item === it.id && editing.field === field) {
      const box = el('div', 'fa-pj-ask fa-pj-editor');
      box.setAttribute('role', 'group');
      box.setAttribute('aria-label', f.edit);
      // One line (the title, the flags) or the ticks: Enter saves; the texts take ⌘/Ctrl+Enter.
      const line = field === 'title' || field === 'flags';
      const id = `fa-pj-edit-${field}`;
      let input;
      if (field === 'blockedBy') {
        const set = picks(it, sh, () => { save.disabled = !ok(); });
        box.append(set);
        input = set.querySelector('input:not(:disabled)');
      } else {
        const label = el('label', null, f.label);
        label.htmlFor = id;
        input = el(line ? 'input' : 'textarea');
        input.id = id;
        if (!line) { input.rows = field === 'criteria' ? 4 : 5; }
        input.maxLength = f.max;
        input.value = editing.value;
        box.append(label);
        if (f.help) { const h = el('span', 'meta', f.help); h.id = `${id}-help`; input.setAttribute('aria-describedby', h.id); box.append(h); }
        box.append(input);
        input.addEventListener('input', () => { editing.value = input.value; save.disabled = !ok(); });
      }
      const note = pj.note && pj.note.item === it.id && !editing.sent ? pj.note.text : '';
      const save = button('fa-pj-btn primary fa-pj-save', editing.sent ? 'Kaydediliyor…' : 'Kaydet', () => {
        if (pj.writing || !editing) { return; }
        editing.sent = 'posted';
        post({ op: 'itemEdit', item: it.id, fields: fieldsOf(it, field, editing.value), rev: Number.isInteger(it.rev) ? it.rev : null });
        FS.redraw();
      });
      const cancel = button('fa-pj-btn fa-pj-no', 'İptal', () => { editing = null; FS.redraw(); });
      function ok() { return !busy && !editing.sent && (field !== 'title' || !!editing.value.trim()); }
      save.disabled = !ok();
      cancel.disabled = !!editing.sent;
      box.addEventListener('keydown', (e) => {
        if (e.key === 'Escape' && !editing.sent) { e.preventDefault(); e.stopPropagation(); editing = null; FS.redraw(); }
        else if (e.key === 'Enter' && !e.target.closest('button') && (field === 'title' || field === 'flags' || field === 'blockedBy' || e.metaKey || e.ctrlKey) && !e.isComposing) { e.preventDefault(); if (ok()) { save.click(); } }
      });
      const acts = el('div', 'row fa-pj-askacts');
      acts.append(cancel, save);
      if (note) { const n = el('p', 'fa-pj-note', note); n.setAttribute('role', 'alert'); box.append(n); }
      box.append(acts);
      if (editing.sent) { box.setAttribute('aria-busy', 'true'); }
      // Opened: the whole editor brought into view (its buttons too), its first field in focus.
      setTimeout(() => { if (editing && editing.item === it.id && editing.field === field && !editing.sent && !box.contains(document.activeElement)) { box.scrollIntoView({ block: 'nearest' }); if (input) { input.focus({ preventScroll: true }); } } }, 0);
      return box;
    }
    const open = () => {
      if (pj.writing) { return; }
      // What it waits for starts as the ids the project has (see `picks`).
      const value = field === 'blockedBy' ? textOf(it, field).filter((i) => sh.byId.has(i)) : textOf(it, field);
      editing = { item: it.id, field, value, sent: '' };
      asking = null;
      FS.redraw();
    };
    const wrap = el('div', `fa-pj-editable fa-pj-ed-${field}`);
    wrap.dataset.field = field;
    const body = shown || button('fa-pj-none', f.none, open);
    if (shown) {
      shown.title = 'Düzenlemek için tıkla';
      shown.addEventListener('click', (e) => { if (!e.target.closest('a, button') && !String(getSelection())) { open(); } });
    }
    const pen = button('fa-pj-pen', '', open);
    pen.setAttribute('aria-label', f.edit);
    pen.title = f.edit;
    pen.append(icon('pencil', 13));
    pen.disabled = busy;
    if (!shown) { body.disabled = busy; }
    wrap.append(body, pen);
    return wrap;
  }

  /** The item's agent settings (`item.set`): what its agent starts with, each by its words, and
   * the suggestions offered for it (the hub's contract, schema/hub/item-run.json, decides; a
   * full model name such as claude-opus-5-5 is taken too). */
  const SETTINGS = [
    ['tool', 'Araç', ['claude']],
    ['model', 'Model', ['fable', 'opus', 'sonnet', 'haiku']],
    ['effort', 'Efor', ['low', 'medium', 'high', 'xhigh', 'max']],
    ['mode', 'Mod', ['default', 'acceptEdits', 'plan']],
    ['account', 'Hesap', null],
    // Its reviewer's (`review.start`): the tool is the same.
    ['reviewModel', 'İnceleme modeli', ['fable', 'opus', 'sonnet', 'haiku']],
    ['reviewAccount', 'İnceleme hesabı', null],
  ];
  const isAccount = (k) => k === 'account' || k === 'reviewAccount';
  /** One of the item's settings as its file writes it ('' when it writes none). */
  const settingOf = (it, k) => {
    const v = it.settings && typeof it.settings === 'object' ? it.settings[k] : undefined;
    return v === undefined || v === null ? '' : String(v);
  };
  /** "Ajan ayarları": the settings its agent and its reviewer start with, "Varsayılan" where the item
   * writes none; by its pencil or a click, each written (an empty one takes it out) and saved
   * with "Kaydet" (`itemSet`, only the ones changed). Refused, the editor stays open with the
   * hub's words, each next to its field. */
  function settingsPart(it, pj, post) {
    const busy = !!pj.writing;
    const accounts = (Array.isArray(pj.accounts) ? pj.accounts : []).filter((a) => a && a.id);
    const accountName = (id) => { const a = accounts.find((x) => x.id === id); return (a && a.label) || id; };
    if (editing && editing.item === it.id && editing.field === 'settings') {
      const box = el('div', 'fa-pj-ask fa-pj-editor fa-pj-setting');
      box.setAttribute('role', 'group');
      box.setAttribute('aria-label', 'Ajan ayarlarını düzenle');
      const refused = pj.note && pj.note.item === it.id && !editing.sent ? pj.note : null;
      const help = el('span', 'meta', 'Boş bırakılan, ajan başlarken varsayılanını alır.');
      box.append(el('span', 'fa-pj-label', 'Ajan ayarları'), help);
      let first = null;
      for (const [k, words, offer] of SETTINGS) {
        const id = `fa-pj-set-${k}`;
        const label = el('label', null, words);
        label.htmlFor = id;
        let input;
        if (isAccount(k)) {
          input = el('select', 'fa-pj-acct');
          const now = editing.value[k];
          const opts = [['', 'Varsayılan'], ...accounts.map((a) => [a.id, `${a.label || a.id}${a.signedIn === false ? ' (oturum kapalı)' : ''}`])];
          if (now && !accounts.some((a) => a.id === now)) { opts.push([now, `${now} (listede yok)`]); }
          for (const [v, w] of opts) { const o = el('option', null, w); o.value = v; if (v === now) { o.selected = true; } input.append(o); }
          input.addEventListener('change', () => { editing.value[k] = input.value; save.disabled = !ok(); });
        } else {
          input = el('input');
          input.maxLength = 200;
          input.value = editing.value[k];
          input.placeholder = 'Varsayılan';
          input.autocomplete = 'off';
          input.spellcheck = false;
          const list = el('datalist');
          list.id = `${id}-offer`;
          for (const v of offer) { const o = el('option'); o.value = v; list.append(o); }
          input.setAttribute('list', list.id);
          box.append(list);
          input.addEventListener('input', () => { editing.value[k] = input.value; save.disabled = !ok(); });
        }
        input.id = id;
        input.disabled = !!editing.sent;
        const row = el('div', `col fa-pj-setrow fa-pj-set-${k}`);
        row.append(label, input);
        const why = refused && refused.fields && typeof refused.fields[k] === 'string' ? refused.fields[k] : '';
        if (why) {
          const n = el('p', 'fa-pj-note fa-pj-fieldnote', why);
          n.id = `${id}-why`;
          input.setAttribute('aria-invalid', 'true');
          input.setAttribute('aria-describedby', n.id);
          row.append(n);
        }
        box.append(row);
        if (!first || why && !first.why) { first = { input, why: !!why }; }
      }
      const changed = () => {
        const out = {};
        for (const [k] of SETTINGS) { if (editing.value[k].trim() !== settingOf(it, k).trim()) { out[k] = editing.value[k].trim(); } }
        return out;
      };
      const save = button('fa-pj-btn primary fa-pj-save', editing.sent ? 'Kaydediliyor…' : 'Kaydet', () => {
        if (!ok()) { return; }
        editing.sent = 'posted';
        post({ op: 'itemSet', item: it.id, fields: changed(), rev: Number.isInteger(it.rev) ? it.rev : null });
        FS.redraw();
      });
      const cancel = button('fa-pj-btn fa-pj-no', 'İptal', () => { editing = null; FS.redraw(); });
      function ok() { return !busy && !editing.sent && Object.keys(changed()).length > 0; }
      save.disabled = !ok();
      cancel.disabled = !!editing.sent;
      box.addEventListener('keydown', (e) => {
        if (e.key === 'Escape' && !editing.sent) { e.preventDefault(); e.stopPropagation(); editing = null; FS.redraw(); }
        else if (e.key === 'Enter' && e.target.tagName === 'INPUT' && !e.isComposing) { e.preventDefault(); if (ok()) { save.click(); } }
      });
      // Refused: said under the fields; each one by its field when the hub named them.
      const named = refused && refused.fields && Object.keys(refused.fields).length;
      const said = !refused ? '' : named ? 'Ayarlar kaydedilmedi: uygun olmayanlar alanlarının altında yazıyor.' : refused.text;
      if (said) { const n = el('p', 'fa-pj-note', said); n.setAttribute('role', 'alert'); box.append(n); }
      const acts = el('div', 'row fa-pj-askacts');
      acts.append(cancel, save);
      box.append(acts);
      if (editing.sent) { box.setAttribute('aria-busy', 'true'); }
      setTimeout(() => { if (editing && editing.item === it.id && editing.field === 'settings' && !editing.sent && !box.contains(document.activeElement)) { box.scrollIntoView({ block: 'nearest' }); if (first) { first.input.focus({ preventScroll: true }); } } }, 0);
      return box;
    }
    const open = () => {
      if (pj.writing) { return; }
      const value = {};
      for (const [k] of SETTINGS) { value[k] = settingOf(it, k); }
      editing = { item: it.id, field: 'settings', value, sent: '' };
      asking = null;
      FS.redraw();
    };
    const shown = el('div', 'col fa-pj-settings');
    shown.title = 'Düzenlemek için tıkla';
    shown.append(el('span', 'fa-pj-label', 'Ajan ayarları'));
    const grid = el('dl', 'fa-pj-setgrid');
    for (const [k, words] of SETTINGS) {
      const v = settingOf(it, k);
      const dd = el('dd', `fa-pj-set-${k}${v ? ' mono' : ' meta'}`, v ? (isAccount(k) ? accountName(v) : v) : 'Varsayılan');
      grid.append(el('dt', 'meta', words), dd);
    }
    shown.append(grid);
    shown.addEventListener('click', (e) => { if (!e.target.closest('a, button') && !String(getSelection())) { open(); } });
    const wrap = el('div', 'fa-pj-editable fa-pj-ed-settings');
    wrap.dataset.field = 'settings';
    const pen = button('fa-pj-pen', '', open);
    pen.setAttribute('aria-label', 'Ajan ayarlarını düzenle');
    pen.title = 'Ajan ayarlarını düzenle';
    pen.append(icon('pencil', 13));
    pen.disabled = busy;
    wrap.append(shown, pen);
    return wrap;
  }

  /** `fn` once this draw is in the page and what else it queued has run (a scroll it keeps put
   *  back first): two microtasks on, so before any timer, even in a window that is hidden. */
  const afterDraw = (fn) => { Promise.resolve().then(() => Promise.resolve()).then(fn); };

  function detail(it, sh, pj, post) {
    const a = el('aside', 'fa-pj-det');
    a.setAttribute('aria-label', 'Madde ayrıntısı');
    if (!it) { return a; }
    const inner = el('div', 'in');
    const top = el('div', 'row');
    top.append(el('span', 'mono meta', it.id), pill(statusOf(it)));
    if (it.error) { inner.append(top, el('h2', null, it.id)); } else { settle(it, pj); inner.append(top, editable(it, 'title', el('h2', null, it.title || it.id), pj, post)); }
    if (it.error) {
      const box = el('div', 'fa-pj-err');
      box.setAttribute('role', 'alert');
      box.append(el('b', null, whereBad(it)), el('span', null, whyBad(it)));
      inner.append(box);
      // One that cannot be read can still be deleted (the hub deletes its file all the same).
      const acts = el('div', 'col fa-pj-acts');
      if (pj.note && pj.note.item === it.id) { const n = el('p', 'fa-pj-note', pj.note.text); n.setAttribute('role', 'alert'); acts.append(n); }
      const row = el('div', 'row wrap');
      const d = deleter(it, sh, pj, post);
      if (deleting && deleting.item === it.id) { acts.append(d); } else { row.append(d); acts.append(row); }
      inner.append(acts);
      a.append(inner);
      return a;
    }
    // Its flags as v2 shows them ("#risky"), written as v2 asks for them: with commas.
    let tags = null;
    if (arr(it.flags).length) { tags = el('div', 'row wrap fa-pj-flags'); for (const f of it.flags) { tags.append(el('span', 'fa-pj-flag', `#${f}`)); } }
    inner.append(editable(it, 'flags', tags, pj, post));
    inner.append(editable(it, 'description', it.description ? el('p', 'desc', it.description) : null, pj, post));
    const c = Array.isArray(it.criteria) ? it.criteria : [];
    let crits = null;
    if (c.length) {
      const col = el('div', 'col');
      crits = col;
      const h = el('div', 'row');
      const [d, n] = criteria(it);
      h.append(el('span', 'fa-pj-label', 'Kabul ölçütleri'), el('span', 'meta end', `${d}/${n}`));
      col.append(h);
      for (const x of c) {
        const r = el('div', 'crit');
        r.setAttribute('role', 'checkbox');
        r.setAttribute('aria-checked', x.done ? 'true' : 'false');
        r.setAttribute('aria-readonly', 'true');
        const box = el('span', `check${x.done ? ' on' : ''}`);
        box.setAttribute('aria-hidden', 'true');
        if (x.done) { box.append(icon('check', 11)); }
        r.append(box, el('span', x.done ? 'tx2' : '', x.text || ''));
        col.append(r);
      }
    }
    inner.append(editable(it, 'criteria', crits, pj, post));
    if (it.result) { const col = el('div', 'col'); col.append(el('span', 'fa-pj-label', 'Sonuç'), el('p', 'desc', it.result)); inner.append(col); }
    inner.append(settingsPart(it, pj, post));
    const w = worker(it);
    const had = lastWorker(it);
    if (w || had) {
      const who = w || { name: had.nickname || had.account || '', live: false };
      const r = el('div', 'row fa-pj-who');
      const words = el('div', 'col');
      const closed = chatClosed(it);
      const meta = el('span', 'meta', who.live ? 'Bu maddede çalışıyor' : w && !w.closed ? 'Maddenin sahibi' : 'Bu maddede çalıştı');
      if (closed) { meta.append(document.createTextNode(' '), closedMark(true)); }
      words.append(el('span', 'nm', who.name), meta);
      r.append(icon('user', 15), words);
      // The chat that worked on it last, whatever became of it: the hub opens it, opens it
      // again, or takes its session up in a new one.
      if (had) {
        const say = it.status === 'running' ? 'Sohbete git' : 'Sürdür';
        const go = button('fa-pj-btn fa-pj-chat', pj.writing === it.id ? `${say}…` : say, () => {
          if (pj.writing) { return; }
          post({ op: 'itemContinue', item: it.id });
        });
        go.disabled = !!pj.writing;
        // v2's words for it on a chat closed when its item was done.
        if (closed) { go.title = 'İşi bitince kapanan sohbeti kaldığı yerden aç'; }
        r.append(el('span', 'grow'), go);
      }
      inner.append(r);
    }
    if (it.branch) { const r = el('div', 'row meta'); r.append(icon('branch', 12), el('span', 'mono ell', it.branch)); inner.append(r); }
    const named = (ids, lead) => {
      if (!ids.length) { return null; }
      const r = el('div', 'row meta fa-pj-deps');
      r.append(icon('link', 12), el('span', null, `${lead}: ${ids.map((id) => { const d = sh.byId.get(id); return d ? `${id} ${d.title || ''}`.trim() : id; }).join(', ')}`));
      return r;
    };
    // What it waits for and is not done yet; when all of it is, what it waited for (v2's
    // "Bekledikleri"). Written with v2's "Neyi Bekliyor…".
    const waits = waitsFor(it, sh);
    inner.append(editable(it, 'blockedBy', waits.length ? named(waits, 'Bunu bekliyor') : named(arr(it.blockedBy), 'Bekledikleri'), pj, post, sh));
    const waited = named(it.blocked || [], 'Bunu bekleyen');
    if (waited) { inner.append(waited); }
    const plan = planner(it, sh, pj, post);
    if (plan) { inner.append(plan); }
    inner.append(actions(it, sh, pj, post));
    a.append(inner);
    return a;
  }

  const button = (cls, words, go) => {
    const b = el('button', cls, words);
    b.type = 'button';
    b.addEventListener('click', go);
    return b;
  };

  /** What the item's status may become from the detail, as [to, words, kind]: design/'s
   * "İncelemeye gönder" while it is not done; "Kabul et" and "Yeniden aç" once it is; "Bırak"
   * for any not ended (never the project's goal); "Geri al" for a dropped one. */
  const moves = (it, sh) => {
    const out = [];
    const s = it.status;
    if (s === 'toReview' || s === 'done') { out.push(['accepted', 'Kabul et', 'primary'], ['reopened', 'Yeniden aç', '']); }
    else if (s === 'accepted') { out.push(['reopened', 'Yeniden aç', '']); }
    else if (s === 'dropped') { out.push(['todo', 'Geri al', '']); }
    else { out.push(['toReview', 'İncelemeye gönder', 'ghost']); }
    if (s !== 'dropped' && s !== 'accepted' && it.id !== sh.rootId) { out.push(['dropped', 'Bırak', 'ghost']); }
    return out;
  };

  /** Whether "Ajan başlat" is offered: an item to do (or reopened), not a draft nor the goal,
   * waiting for nothing, with no agent at work on it. (The hub refuses the rest all the same.) */
  const startable = (it, sh) => !it.draft && (it.status === 'todo' || it.status === 'reopened')
    && it.id !== sh.rootId && !waitsFor(it, sh).length && !(worker(it) || {}).live;

  /** "Ajan başlat" with the account it starts with: the one the item used last when it says one,
   * else the first signed in; a choice among them when there is more than one, the signed-out
   * ones last and said so (the hub then says how to sign in). */
  function starter(it, pj, post) {
    const row = el('div', 'row wrap fa-pj-start');
    const all = (Array.isArray(pj.accounts) ? pj.accounts : []).filter((a) => a && a.id);
    const out = (a) => a.signedIn === false;
    const accounts = all.filter((a) => !out(a)).concat(all.filter(out));
    const name = (id) => { const a = all.find((x) => x.id === id); return (a && a.label) || id; };
    const last = it.runtime && typeof it.runtime.account === 'string' ? it.runtime.account : '';
    const choices = (last ? [['', `Son kullanılan: ${name(last)}`]] : []).concat(accounts.filter((a) => a.id !== last).map((a) => [a.id, `${a.label || a.id}${out(a) ? ' (oturum kapalı)' : ''}`]));
    let pick = startWith.has(it.id) ? startWith.get(it.id) : (choices.length ? choices[0][0] : '');
    if (!choices.some(([v]) => v === pick)) { pick = choices.length ? choices[0][0] : ''; }
    const busy = !!pj.writing;
    const go = button('fa-pj-btn primary fa-pj-go-agent', pj.writing === it.id ? 'Ajan başlatılıyor…' : 'Ajan başlat', () => {
      if (pj.writing) { return; }
      const msg = { op: 'itemStart', item: it.id, rev: Number.isInteger(it.rev) ? it.rev : null };
      if (pick) { msg.account = pick; }
      post(msg);
    });
    go.disabled = busy || !choices.length;
    if (choices.length > 1) {
      const sel = el('select', 'fa-pj-acct');
      sel.setAttribute('aria-label', 'Ajanın hesabı');
      for (const [v, words] of choices) { const o = el('option', null, words); o.value = v; if (v === pick) { o.selected = true; } sel.append(o); }
      sel.disabled = busy;
      sel.addEventListener('change', () => { startWith.set(it.id, sel.value); pick = sel.value; });
      row.append(sel);
    }
    row.append(go);
    // One account and no list: which one, and that it is signed out, said beside the button.
    if (choices.length === 1 && choices[0][0]) {
      const a = all.find((x) => x.id === choices[0][0]);
      if (a && out(a)) { row.append(el('span', 'meta', `${a.label || a.id}: oturum kapalı`)); }
    }
    if (!choices.length) { row.append(el('span', 'meta', 'Hesap yok: Hesaplar\'da bir hesap ekle.')); }
    if (pj.writing === it.id) { row.setAttribute('aria-busy', 'true'); }
    return row;
  }

  /** How many items are under `id`, at any depth (what "Sil" deletes with it). */
  /** How many drafts are under `id` (not `id` itself), as the hub's `plan.accept` takes them. */
  const draftsUnder = (sh, id) => {
    let n = 0;
    for (const x of sh.byId.values()) {
      if (!x.draft || x.id === id) { continue; }
      for (let p = x.parent, hops = 0; p && hops < 64; p = (sh.byId.get(p) || {}).parent, hops++) { if (p === id) { n++; break; } }
    }
    return n;
  };
  /** A planner's drafts under `it` (v2's): how many, "Planı kabul et" (`planAccept`: each to
   * do) and "Taslakları sil", which asks first (v2's "… altındaki bütün taslaklar silinsin
   * mi?"; "İptal" or Esc deletes nothing). None when there are none. Refused, why under it. */
  function planner(it, sh, pj, post) {
    const n = draftsUnder(sh, it.id);
    if (planning && planning.item === it.id && settled(planning, it.id, pj)) { planning = null; }
    if (!n) { return null; }
    const mine = planning && planning.item === it.id ? planning : null;
    const busy = !!pj.writing;
    const box = el('div', 'fa-pj-ask fa-pj-plan');
    box.setAttribute('role', 'group');
    box.setAttribute('aria-label', 'Taslaklar');
    const head = el('div', 'row');
    const tag = el('span', 'fa-pj-draftn');
    tag.append(icon('spark', 12), document.createTextNode(`${n} taslak iş`));
    head.append(el('span', 'fa-pj-label', 'Alt işler'), tag);
    // Its versions (v2's "Taslak · N. sürüm"): asked once; "Geri al" (the draft goes back to
    // the version before) and "önceki sürümle karşılaştır" when there is one before.
    const pv = (pj.plans || {})[it.id];
    if (!pv) {
      const k = `${pj.pick}\n${it.id}`;
      if (!versionsAsked.has(k)) { versionsAsked.add(k); Promise.resolve().then(() => post({ op: 'planVersions', item: it.id })); }
    } else if (pv.version) {
      head.append(el('span', 'fa-pj-ver', `${pv.version}. sürüm`));
    }
    if (pv && pv.canUndo && !(mine && mine.ask)) {
      head.append(el('span', 'grow'));
      const undoing = pj.writing === it.id && !(mine && mine.sent);
      // As v2's, unasked: only drafts are deleted (an item that is no draft under one moves up).
      const undo = button('fa-pj-btn ghost fa-pj-undo', undoing ? 'Geri alınıyor…' : 'Geri al', () => {
        if (pj.writing) { return; }
        post({ op: 'planUndo', item: it.id });
      });
      undo.title = 'Taslak bir önceki sürümüne döner';
      // Not while its drafts are being kept as a version.
      undo.disabled = busy || !!pv.busy;
      const open = comparing === it.id;
      const cmp = button('fa-pj-btn ghost fa-pj-compare', open ? 'karşılaştırmayı kapat' : 'önceki sürümle karşılaştır', () => { comparing = open ? null : it.id; FS.redraw(); });
      cmp.setAttribute('aria-expanded', String(open));
      head.append(undo, cmp);
    }
    box.append(head);
    if (pv && pv.canUndo && comparing === it.id && !(mine && mine.ask)) { box.append(changes(it, sh, pv)); }
    const note = pj.note && pj.note.item === it.id && !(mine && mine.sent) ? pj.note.text : '';
    if (note) { const t = el('p', 'fa-pj-note', note); t.setAttribute('role', 'alert'); box.append(t); }
    const acts = el('div', 'row wrap fa-pj-askacts');
    const name = it.title || it.id;
    if (mine && mine.ask) {
      const q = el('p', 'fa-pj-q', `${name} altındaki bütün taslaklar silinsin mi?`);
      q.id = 'fa-pj-plan-q';
      box.setAttribute('role', 'alertdialog');
      box.setAttribute('aria-describedby', q.id);
      const no = button('fa-pj-btn fa-pj-no', 'İptal', () => { planning = null; FS.redraw(); });
      const go = button('fa-pj-btn danger fa-pj-go', mine.sent ? 'Siliniyor…' : 'Taslakları sil', () => {
        if (busy || mine.sent) { return; }
        mine.sent = 'posted';
        post({ op: 'planDiscard', item: it.id });
        FS.redraw();
      });
      no.disabled = !!mine.sent;
      go.disabled = busy || !!mine.sent;
      box.addEventListener('keydown', (e) => {
        if (e.key === 'Escape' && !mine.sent) { e.preventDefault(); e.stopPropagation(); planning = null; FS.redraw(); }
      });
      acts.append(no, go);
      box.append(q, acts);
      const was = mine;
      setTimeout(() => { if (planning === was && !was.sent && !box.contains(document.activeElement)) { box.scrollIntoView({ block: 'nearest' }); no.focus({ preventScroll: true }); } }, 0);
      return box;
    }
    const taking = mine && mine.sent;
    const yes = button('fa-pj-btn primary fa-pj-accept', taking ? 'Kabul ediliyor…' : 'Planı kabul et', () => {
      if (busy) { return; }
      planning = { item: it.id, ask: false, sent: 'posted' };
      post({ op: 'planAccept', item: it.id });
      FS.redraw();
    });
    const drop = button('fa-pj-btn ghost danger fa-pj-discard', 'Taslakları sil', () => { planning = { item: it.id, ask: true, sent: '' }; FS.redraw(); });
    yes.disabled = busy;
    drop.disabled = busy;
    acts.append(drop, yes);
    box.append(acts);
    return box;
  }
  /** What changed from the version before (v2's marks, the criteria taken out, and "Önceki
   * sürümde vardı" with what was taken out). */
  function changes(it, sh, pv) {
    const box = el('div', 'fa-pj-changes');
    box.setAttribute('aria-label', 'Önceki sürümle karşılaştırma');
    const titled = new Map();
    for (const x of sh.byId.values()) { if (x.draft) { titled.set(String(x.title || '').trim().toLowerCase(), x.title || x.id); } }
    const marks = Object.entries(pv.marks || {});
    const dropped = pv.dropped || {};
    const removed = Array.isArray(pv.removed) ? pv.removed : [];
    if (!marks.length && !removed.length && !Object.keys(dropped).length) { box.append(el('p', 'meta', 'Önceki sürümle aynı.')); return box; }
    const list = el('ul', 'fa-pj-chlist');
    for (const [t, m] of marks) {
      const li = el('li', 'row');
      li.append(el('span', 'ell grow', titled.get(t) || t), el('span', `fa-pj-pmark ${m === 'new' ? 'nw' : m === 'moved' ? 'mv' : m === 'changed' ? 'ch' : 'ad'}`, markWord(m)));
      list.append(li);
      for (const c of dropped[t] || []) { list.append(el('li', 'meta strike', c)); }
    }
    for (const [t, cs] of Object.entries(dropped)) {
      if (pv.marks && pv.marks[t]) { continue; }
      for (const c of cs) { list.append(el('li', 'meta strike', `${titled.get(t) || t}: ${c}`)); }
    }
    if (marks.length || Object.keys(dropped).length) { box.append(list); }
    if (removed.length) {
      box.append(el('p', 'fa-pj-label', 'Önceki sürümde vardı'));
      const gone = el('ul', 'fa-pj-chlist');
      for (const x of removed) {
        const li = el('li', 'row');
        li.append(el('span', 'ell grow strike', x.title || ''), el('span', 'fa-pj-pmark rm', 'ÇIKARILDI'));
        gone.append(li);
      }
      box.append(gone);
    }
    return box;
  }
  const underCount = (sh, id) => {
    let n = 0;
    for (const x of sh.byId.values()) {
      for (let p = x.parent, hops = 0; p && hops < 64; p = (sh.byId.get(p) || {}).parent, hops++) { if (p === id) { n++; break; } }
    }
    return n;
  };
  /** Whether the add or the delete being sent is done with: written (the hub answered and said
   * nothing), so it closes; refused, it stays open with the hub's words. */
  const settled = (what, id, pj) => {
    if (what.sent === 'posted' && pj.writing === id) { what.sent = 'writing'; }
    if (what.sent === 'writing' && pj.writing !== id) {
      if (pj.note && pj.note.item === id) { what.sent = ''; return false; }
      return true;
    }
    return false;
  };
  /** The title of a new item (v2's "… altındaki yeni işin başlığı"), under `adding.parent`:
   * "Ekle" sends it (`itemAdd`); "İptal" or Esc writes nothing. */
  function adder(sh, pj, post) {
    const parent = sh.byId.get(adding.parent);
    const busy = !!pj.writing;
    const box = el('div', 'fa-pj-ask fa-pj-adder');
    box.setAttribute('role', 'group');
    box.setAttribute('aria-label', adding.where === 'list' ? 'Yeni madde' : 'Alt iş ekle');
    const label = el('label', null, `${(parent && (parent.title || parent.id)) || 'Proje'} altındaki yeni işin başlığı`);
    label.htmlFor = 'fa-pj-new';
    const input = el('input');
    input.id = 'fa-pj-new';
    input.maxLength = 200;
    input.value = adding.value;
    const note = pj.note && pj.note.item === adding.parent && !adding.sent ? pj.note.text : '';
    const ok = () => !busy && !adding.sent && !!adding.value.trim();
    const go = button('fa-pj-btn primary fa-pj-go', adding.sent ? 'Ekleniyor…' : 'Ekle', () => {
      if (!ok()) { return; }
      adding.sent = 'posted';
      post({ op: 'itemAdd', parent: adding.parent, title: adding.value.trim() });
      FS.redraw();
    });
    const no = button('fa-pj-btn fa-pj-no', 'İptal', () => { adding = null; FS.redraw(); });
    go.disabled = !ok();
    no.disabled = !!adding.sent;
    input.addEventListener('input', () => { adding.value = input.value; go.disabled = !ok(); });
    box.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !adding.sent) { e.preventDefault(); e.stopPropagation(); adding = null; FS.redraw(); }
      else if (e.key === 'Enter' && !e.target.closest('button') && !e.isComposing) { e.preventDefault(); go.click(); }
    });
    const acts = el('div', 'row fa-pj-askacts');
    acts.append(no, go);
    box.append(label, input);
    if (note) { const n = el('p', 'fa-pj-note', note); n.setAttribute('role', 'alert'); box.append(n); }
    box.append(acts);
    if (adding.sent) { box.setAttribute('aria-busy', 'true'); }
    const was = adding;
    setTimeout(() => { if (adding === was && !adding.sent && !box.contains(document.activeElement)) { box.scrollIntoView({ block: 'nearest' }); input.focus({ preventScroll: true }); } }, 0);
    return box;
  }
  /** "Sil", or its question in its place (v2's "… silinsin mi?", with how many items go with
   * it; v2's "Sil" and "İptal"): "Sil" sends it (`itemDelete`), "İptal" (in focus) writes nothing. */
  function deleter(it, sh, pj, post) {
    const n = underCount(sh, it.id);
    const name = it.error ? it.id : (it.title || it.id);
    if (!deleting || deleting.item !== it.id) {
      const b = button('fa-pj-btn ghost danger fa-pj-del', 'Sil', () => { deleting = { item: it.id, sent: '' }; asking = null; adding = null; moving = null; FS.redraw(); });
      b.disabled = !!pj.writing;
      return b;
    }
    const box = el('div', 'fa-pj-ask fa-pj-deleting');
    box.setAttribute('role', 'alertdialog');
    box.setAttribute('aria-label', 'Maddeyi sil');
    const q = el('p', 'fa-pj-q', n ? `${name} ve altındaki ${n} iş silinsin mi?` : `${name} silinsin mi?`);
    q.id = 'fa-pj-del-q';
    const more = el('p', 'meta', n ? 'Dosyaları ve kayıtları .faustian/project klasöründen silinir.' : 'Dosyası ve kaydı .faustian/project klasöründen silinir.');
    box.setAttribute('aria-describedby', q.id);
    const no = button('fa-pj-btn fa-pj-no', 'İptal', () => { deleting = null; FS.redraw(); });
    const go = button('fa-pj-btn danger fa-pj-go', deleting.sent ? 'Siliniyor…' : 'Sil', () => {
      if (pj.writing || deleting.sent) { return; }
      deleting.sent = 'posted';
      post({ op: 'itemDelete', item: it.id, withChildren: n > 0 });
      FS.redraw();
    });
    no.disabled = !!deleting.sent;
    go.disabled = !!pj.writing || !!deleting.sent;
    box.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !deleting.sent) { e.preventDefault(); e.stopPropagation(); deleting = null; FS.redraw(); }
    });
    const acts = el('div', 'row fa-pj-askacts');
    acts.append(no, go);
    box.append(q, more, acts);
    if (deleting.sent) { box.setAttribute('aria-busy', 'true'); }
    const was = deleting;
    setTimeout(() => { if (deleting === was && !deleting.sent && !box.contains(document.activeElement)) { box.scrollIntoView({ block: 'nearest' }); no.focus({ preventScroll: true }); } }, 0);
    return box;
  }

  /** The items under the same parent as `it` (the goal's when its own is not there), in the
   * list's order: where "Yukarı" and "Aşağı" move it among. */
  const siblings = (it, sh) => {
    const of = (x) => (x.parent && sh.byId.has(x.parent) ? x.parent : sh.rootId);
    const ord = (a, b) => String(a.order || '').localeCompare(String(b.order || '')) || String(a.number || '').localeCompare(String(b.number || ''), undefined, { numeric: true });
    return [...sh.byId.values()].filter((x) => x.id !== sh.rootId && of(x) === of(it)).sort(ord);
  };
  /** v2's "Şunun altına taşı…": the project's goal and its other items to put `it` under, its
   * own place ticked; under itself or an item under it, not (the hub would refuse it). "Taşı"
   * sends it (`itemMove {parent}`). "Yukarı" and "Aşağı" move it among the items beside it at
   * once (`before`, `after`). */
  function mover(it, sh, pj, post) {
    const busy = !!pj.writing || !!moving.sent;
    const box = el('div', 'fa-pj-ask fa-pj-moving');
    box.setAttribute('role', 'group');
    box.setAttribute('aria-label', 'Şunun altına taşı');
    const now = it.parent && sh.byId.has(it.parent) ? it.parent : sh.rootId;
    // Its place among the items beside it.
    const sib = siblings(it, sh);
    const at = sib.findIndex((x) => x.id === it.id);
    const order = el('div', 'row fa-pj-order');
    const up = button('fa-pj-btn fa-pj-up', 'Yukarı', () => { if (!busy) { moving.sent = 'posted'; moving.keep = true; post({ op: 'itemMove', item: it.id, before: sib[at - 1].id }); FS.redraw(); } });
    const down = button('fa-pj-btn fa-pj-down', 'Aşağı', () => { if (!busy) { moving.sent = 'posted'; moving.keep = true; post({ op: 'itemMove', item: it.id, after: sib[at + 1].id }); FS.redraw(); } });
    up.disabled = busy || at <= 0;
    down.disabled = busy || at < 0 || at >= sib.length - 1;
    order.append(el('span', 'meta grow', at >= 0 ? `Yanındakiler arasında ${at + 1}. sırada (${sib.length} iş)` : ''), up, down);
    // Where it goes: under the goal or another item.
    const set = el('fieldset', 'fa-pj-waits');
    set.append(el('legend', null, `${it.title || it.id} şunun altına taşınsın…`));
    const under = new Set([it.id]);
    for (let grew = true; grew;) {
      grew = false;
      for (const x of sh.byId.values()) { if (!under.has(x.id) && x.parent && under.has(x.parent)) { under.add(x.id); grew = true; } }
    }
    const listed = [...sh.phases.flatMap((ph) => [ph.item, ...ph.rows]), ...sh.loose];
    const goal = sh.byId.get(sh.rootId);
    const list = el('div', 'fa-pj-waitlist');
    list.setAttribute('role', 'radiogroup');
    for (const x of [goal, ...listed]) {
      if (!x || x.id === it.id) { continue; }
      const row = el('label', 'fa-pj-wait');
      const rb = el('input');
      rb.type = 'radio';
      rb.name = 'fa-pj-move-to';
      rb.value = x.id;
      rb.checked = moving.to === x.id;
      const inside = under.has(x.id);
      rb.disabled = busy || inside;
      if (rb.disabled) { row.classList.add('off'); }
      rb.addEventListener('change', () => { if (rb.checked) { moving.to = x.id; go.disabled = busy || moving.to === now; } });
      row.append(rb, el('span', 'mono meta', x.id), el('span', 'ell grow', x.title || x.id));
      row.append(el('span', 'meta', x.id === sh.rootId ? 'Projenin hedefi' : inside ? 'Kendi altında' : x.id === now ? 'Şu anki yeri' : ''));
      if (inside) { row.title = 'Bir iş kendi altına ya da altındakilerden birinin altına taşınamaz.'; }
      list.append(row);
    }
    set.append(list);
    const note = pj.note && pj.note.item === it.id && !moving.sent ? pj.note.text : '';
    const no = button('fa-pj-btn fa-pj-no', 'Vazgeç', () => { moving = null; FS.redraw(); });
    const go = button('fa-pj-btn primary fa-pj-go', moving.sent ? 'Taşınıyor…' : 'Taşı', () => {
      if (busy || moving.to === now) { return; }
      moving.sent = 'posted';
      moving.keep = false;
      post({ op: 'itemMove', item: it.id, parent: moving.to });
      FS.redraw();
    });
    no.disabled = !!moving.sent;
    go.disabled = busy || moving.to === now;
    box.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !moving.sent) { e.preventDefault(); e.stopPropagation(); moving = null; FS.redraw(); }
      else if (e.key === 'Enter' && !e.target.closest('button') && !e.isComposing) { e.preventDefault(); go.click(); }
    });
    const acts = el('div', 'row fa-pj-askacts');
    acts.append(no, go);
    box.append(order, set);
    if (note) { const n = el('p', 'fa-pj-note', note); n.setAttribute('role', 'alert'); box.append(n); }
    box.append(acts);
    if (moving.sent) { box.setAttribute('aria-busy', 'true'); }
    const was = moving;
    setTimeout(() => { if (moving === was && !moving.sent && !box.contains(document.activeElement)) { box.scrollIntoView({ block: 'nearest' }); const c = list.querySelector('input:checked') || list.querySelector('input:not(:disabled)'); if (c) { c.focus({ preventScroll: true }); } } }, 0);
    return box;
  }

  /** The detail's buttons; the question of "Yeniden aç" or "Bırak" in their place; the hub's
   * refusal of the last one (the item changed meanwhile: it is read again) above them. */
  function actions(it, sh, pj, post) {
    const box = el('div', 'col fa-pj-acts');
    const busy = !!pj.writing;
    const send = (to, comment) => {
      if (pj.writing) { return; }
      asking = null;
      reason = '';
      post({ op: 'itemStatus', item: it.id, to, comment: comment || '', rev: Number.isInteger(it.rev) ? it.rev : null });
    };
    // Said in the editor (or the new item's title) while one is open on the item.
    const elsewhere = (editing && editing.item === it.id) || (adding && adding.where === 'detail' && adding.parent === it.id) || (moving && moving.item === it.id) || (helping && helping.item === it.id);
    const note = pj.note && pj.note.item === it.id && !elsewhere ? pj.note.text : '';
    if (note) {
      const n = el('p', 'fa-pj-note', note);
      n.setAttribute('role', 'alert');
      box.append(n);
    }
    if (adding && adding.where === 'detail' && adding.parent === it.id) { box.append(adder(sh, pj, post)); return box; }
    if (deleting && deleting.item === it.id) { box.append(deleter(it, sh, pj, post)); return box; }
    if (moving && moving.item === it.id) { box.append(mover(it, sh, pj, post)); return box; }
    if (helping && helping.where === 'detail' && helping.item === it.id) { box.append(helper(it, sh, pj, post)); return box; }
    if (asking && asking.item === it.id) {
      const reopen = asking.to === 'reopened';
      const q = el('div', 'fa-pj-ask');
      q.setAttribute('role', 'group');
      q.setAttribute('aria-label', reopen ? 'Maddeyi yeniden aç' : 'Maddeyi bırak');
      const id = 'fa-pj-reason';
      const label = el('label', null, reopen ? 'Ajana ne değişmeli?' : 'Neden bırakılıyor? (isteğe bağlı)');
      label.htmlFor = id;
      const text = el('textarea');
      text.id = id;
      text.rows = 3;
      text.maxLength = 4000;
      text.value = reason;
      const go = button(`fa-pj-btn primary fa-pj-go`, reopen ? 'Yeniden aç' : 'Bırak', () => send(asking.to, reason.trim()));
      const no = button('fa-pj-btn fa-pj-no', 'Vazgeç', () => { asking = null; reason = ''; FS.redraw(); });
      go.disabled = busy || (reopen && !reason.trim());
      text.addEventListener('input', () => { reason = text.value; go.disabled = !!pj.writing || (reopen && !reason.trim()); });
      q.addEventListener('keydown', (e) => {
        if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); asking = null; reason = ''; FS.redraw(); }
      });
      const acts = el('div', 'row fa-pj-askacts');
      acts.append(no, go);
      q.append(label, text, acts);
      box.append(q);
      // Seen where it opened (in a small window it opens under the panel's fold) and the
      // keyboard in it; once the page is drawn, not on a timer (a hidden window's sleep).
      afterDraw(() => {
        if (!q.isConnected) { return; }
        q.scrollIntoView({ block: 'nearest' });
        if (!q.contains(document.activeElement)) { text.focus({ preventScroll: true }); }
      });
      return box;
    }
    if (startable(it, sh)) { box.append(starter(it, pj, post)); }
    const row = el('div', 'row wrap');
    for (const [to, words, kind] of moves(it, sh)) {
      const b = button(`fa-pj-btn${kind ? ` ${kind}` : ''}`, pj.writing === it.id ? `${words}…` : words, () => {
        if (to === 'reopened' || to === 'dropped') { asking = { item: it.id, to }; reason = ''; FS.redraw(); }
        else { send(to); }
      });
      b.dataset.to = to;
      b.disabled = busy;
      row.append(b);
    }
    // v2's "Bir ajana incelet" (an item done or to review) and "Bir ajanla planla" (the goal's)
    // or "Parçala" (another item's): which account, then the hub starts its chat.
    const help = (review) => () => {
      helping = { item: it.id, where: 'detail', review, account: '', may: false, sent: '', answers: 0 };
      asking = null; deleting = null; adding = null; editing = null; moving = null; FS.redraw();
    };
    if (it.status === 'done' || it.status === 'toReview') {
      const rv = button('fa-pj-btn ghost fa-pj-review-agent', 'Bir ajana incelet', help(true));
      rv.disabled = busy;
      row.append(rv);
    }
    const pl = button('fa-pj-btn ghost fa-pj-plan-agent', it.id === sh.rootId ? 'Bir ajanla planla' : 'Parçala', help(false));
    pl.disabled = busy;
    row.append(pl);
    // v2's "Alt iş ekle" and "Sil" (never the goal's).
    const child = button('fa-pj-btn ghost fa-pj-child', 'Alt iş ekle', () => { adding = { parent: it.id, where: 'detail', value: '', sent: '' }; asking = null; deleting = null; editing = null; moving = null; FS.redraw(); });
    child.disabled = busy;
    row.append(child);
    if (it.id !== sh.rootId) {
      const move = button('fa-pj-btn ghost fa-pj-move', 'Şunun altına taşı…', () => {
        moving = { item: it.id, to: it.parent && sh.byId.has(it.parent) ? it.parent : sh.rootId, sent: '' };
        asking = null; deleting = null; adding = null; editing = null; FS.redraw();
      });
      move.disabled = busy;
      row.append(move);
    }
    if (it.id !== sh.rootId) { row.append(deleter(it, sh, pj, post)); }
    if (pj.writing === it.id) { row.setAttribute('aria-busy', 'true'); }
    box.append(row);
    return box;
  }

  /** v2's question before a planner or a reviewer starts on `it`: which account ("Hangi hesap
   * planlasın?" / "Hangi hesap incelesin? (çalışandan başka biri)": the signed-in ones first,
   * the item's worker's last for a reviewer, the item's own reviewAccount first when it writes
   * one) and, for a reviewer, whether it may accept or
   * reopen ("Hayır" first, as v2's). "Başlat" sends it (`planStart` / `reviewStart`); "İptal"
   * or Esc starts nothing. */
  function helper(it, sh, pj, post) {
    const h = helping;
    const busy = !!pj.writing || !!h.sent;
    const box = el('div', 'fa-pj-ask fa-pj-helper');
    box.setAttribute('role', 'group');
    box.setAttribute('aria-label', h.review ? 'Bir ajana incelet' : it.id === sh.rootId ? 'Bir ajanla planla' : 'Parçala');
    const all = (Array.isArray(pj.accounts) ? pj.accounts : []).filter((a) => a && a.id);
    const out = (a) => a.signedIn === false;
    const worker = h.review && it.runtime && typeof it.runtime.account === 'string' ? it.runtime.account : '';
    const rank = (a) => (out(a) ? 2 : 0) + (a.id === worker ? 1 : 0);
    const accounts = all.slice().sort((a, b) => rank(a) - rank(b));
    // A reviewer on the item's own reviewAccount ("Ajan ayarları"), first: none is sent, the hub
    // takes the item's (`review.start`).
    const own = h.review ? settingOf(it, 'reviewAccount').trim() : '';
    const ownName = own ? ((all.find((a) => a.id === own) || {}).label || own) : '';
    // Until the user picks one, the item's own goes first whenever it writes one.
    if (own && !h.picked) { h.account = ''; } else if (!(own && h.account === '') && !accounts.some((a) => a.id === h.account)) { h.account = accounts.length ? accounts[0].id : ''; }
    const id = 'fa-pj-helper-acct';
    const label = el('label', null, h.review ? 'Hangi hesap incelesin? (çalışandan başka biri)' : 'Hangi hesap planlasın?');
    label.htmlFor = id;
    box.append(label);
    if (accounts.length || own) {
      const sel = el('select', 'fa-pj-acct');
      sel.id = id;
      if (own) { const o = el('option', null, `Maddenin inceleme hesabı: ${ownName}`); o.value = ''; o.selected = h.account === ''; sel.append(o); }
      for (const a of accounts) {
        const said = [out(a) ? 'oturum kapalı' : '', a.id === worker ? 'çalışan' : ''].filter(Boolean).join(', ');
        const o = el('option', null, `${a.label || a.id}${said ? ` (${said})` : ''}`);
        o.value = a.id;
        if (a.id === h.account) { o.selected = true; }
        sel.append(o);
      }
      sel.disabled = busy;
      sel.addEventListener('change', () => { h.account = sel.value; h.picked = true; });
      box.append(sel);
    } else {
      box.append(el('p', 'meta', 'Hesap yok: Hesaplar\'da bir hesap ekle.'));
    }
    if (h.review) {
      const set = el('fieldset', 'fa-pj-may');
      set.append(el('legend', null, 'Bu inceleyen kabul edebilsin ya da geri gönderebilsin mi?'));
      for (const [may, words] of [[false, 'Hayır: kararı yalnızca bir öneri olsun'], [true, 'Evet: kabul edebilir ya da geri gönderebilir']]) {
        const l = el('label', 'row');
        const r = el('input');
        r.type = 'radio';
        r.name = 'fa-pj-may';
        r.value = may ? 'yes' : 'no';
        r.checked = h.may === may;
        r.disabled = busy;
        r.addEventListener('change', () => { if (r.checked) { h.may = may; } });
        l.append(r, el('span', null, words));
        set.append(l);
      }
      set.append(el('p', 'meta', 'Kayda geçer; yalnızca bu inceleme için'));
      box.append(set);
    }
    const go = button('fa-pj-btn primary fa-pj-go', h.sent ? 'Başlatılıyor…' : 'Başlat', () => {
      if (pj.writing || h.sent || !(h.account || own)) { return; }
      h.sent = 'posted';
      h.answers = pj.startAnswers || 0;
      const msg = { op: h.review ? 'reviewStart' : 'planStart', item: it.id };
      if (h.account) { msg.account = h.account; }
      if (h.review) { msg.mayAccept = h.may; }
      post(msg);
      FS.redraw();
    });
    const no = button('fa-pj-btn fa-pj-no', 'İptal', () => { helping = null; FS.redraw(); });
    go.disabled = busy || !(h.account || own);
    no.disabled = !!h.sent;
    box.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !h.sent) { e.preventDefault(); e.stopPropagation(); helping = null; FS.redraw(); }
    });
    // Refused: why (the hub's, in the user's language where the pane has words for it).
    const note = pj.note && pj.note.item === it.id && !h.sent ? pj.note.text : '';
    if (note) { const n = el('p', 'fa-pj-note', note); n.setAttribute('role', 'alert'); box.append(n); }
    const acts = el('div', 'row fa-pj-askacts');
    acts.append(no, go);
    box.append(acts);
    if (h.sent) { box.setAttribute('aria-busy', 'true'); }
    setTimeout(() => { if (helping === h && !h.sent && !box.contains(document.activeElement)) { box.scrollIntoView({ block: 'nearest' }); (box.querySelector('select') || no).focus({ preventScroll: true }); } }, 0);
    return box;
  }

  /** An empty or failed view, as the design's empty state: what is not there and why. */
  const empty = (title, text, busy) => {
    const e = el('div', 'fa-pj-empty');
    if (busy) { e.setAttribute('aria-busy', 'true'); }
    e.append(icon('board', 22), el('h3', null, title));
    if (text) { e.append(el('p', null, text)); }
    return e;
  };

  /** "Yeni proje": v2's questions in one place ("Proje hangi klasörde?", "Projenin başlığı",
   * "Hedef, bir iki cümleyle (kök iş olur)", "İşlerin başlayacağı dal", "Projenin dosyaları
   * nerede tutulsun?"). "Oluştur" sends them (`projectCreate`); "İptal" or Esc makes nothing.
   * Refused, it stays open with why; a folder that has a project already offers to open that
   * one ("Projeyi aç") when it is on the list. */
  function maker(pj, post) {
    // The hub's answer to what was sent: made (closed), or why not (open again).
    if (making.sent && (pj.createAnswers || 0) > making.answers) {
      if (pj.createNote) { making.sent = ''; } else { making = null; Promise.resolve().then(() => FS.redraw()); return null; }
    }
    const folder = pj.newFolder || '';
    const busy = !!making.sent;
    const box = el('div', 'fa-pj-ask fa-pj-maker');
    box.setAttribute('role', 'group');
    box.setAttribute('aria-labelledby', 'fa-pj-mk-h');
    const h = el('h2', null, 'Yeni proje');
    h.id = 'fa-pj-mk-h';
    const field = (id, words, input) => {
      const f = el('div', 'fa-pj-mkf');
      const l = el('label', null, words);
      l.htmlFor = id;
      input.id = id;
      f.append(l, input);
      return f;
    };
    // The folder: the window's picker, what it gave shown.
    const where = el('div', 'fa-pj-mkf');
    const wl = el('span', 'fa-pj-mkl', 'Proje hangi klasörde?');
    wl.id = 'fa-pj-mk-dirl';
    const dir = el('div', 'row fa-pj-mkdir');
    const path = el('span', folder ? 'fa-pj-path ell' : 'fa-pj-path meta', folder || 'Henüz klasör seçilmedi');
    path.id = 'fa-pj-mk-dir';
    if (folder) { path.title = folder; }
    const pick = button('fa-pj-btn fa-pj-mkpick', 'Klasör seç…', () => post({ op: 'projectFolder' }));
    pick.setAttribute('aria-describedby', 'fa-pj-mk-dirl fa-pj-mk-dir');
    pick.disabled = busy;
    dir.append(path, pick);
    where.append(wl, dir);
    const title = el('input');
    title.maxLength = 200;
    title.value = making.title;
    title.disabled = busy;
    const goal = el('textarea');
    goal.rows = 3;
    goal.value = making.goal;
    goal.disabled = busy;
    const base = el('input');
    base.maxLength = 200;
    base.value = making.base;
    base.placeholder = 'main';
    base.disabled = busy;
    // Where its files are kept: v2's "Depoda" or "Kişisel", each with its word.
    const keep = el('fieldset', 'fa-pj-waits fa-pj-mkkeep');
    keep.append(el('legend', null, 'Projenin dosyaları nerede tutulsun?'));
    for (const [personal, words, hint] of [[false, 'Depoda', 'Farkları görülür, klonlarla paylaşılır; Proje Değişikliklerini İşle ile sen işlersin'], [true, 'Kişisel', 'Yalnızca bu bilgisayarda; depoda hiçbir şey olmaz']]) {
      const row = el('label', 'fa-pj-wait');
      const r = el('input');
      r.type = 'radio';
      r.name = 'fa-pj-mkkeep';
      r.value = personal ? 'personal' : 'repo';
      r.checked = making.personal === personal;
      r.disabled = busy;
      r.addEventListener('change', () => { if (r.checked) { making.personal = personal; } });
      const t = el('span', 'grow');
      t.append(el('span', null, words), el('span', 'meta fa-pj-mkhint', hint));
      row.append(r, t);
      keep.append(row);
    }
    const ok = () => !busy && !!folder && !!making.title.trim();
    const go = button('fa-pj-btn primary fa-pj-go', busy ? 'Oluşturuluyor…' : 'Oluştur', () => {
      if (!ok()) { return; }
      making.sent = 'posted';
      making.answers = pj.createAnswers || 0;
      post({ op: 'projectCreate', folder, title: making.title.trim(), goal: making.goal.trim(), baseBranch: making.base.trim(), personal: making.personal });
      FS.redraw();
    });
    const no = button('fa-pj-btn fa-pj-no', 'İptal', () => { making = null; FS.redraw(); });
    go.disabled = !ok();
    no.disabled = busy;
    title.addEventListener('input', () => { making.title = title.value; go.disabled = !ok(); });
    goal.addEventListener('input', () => { making.goal = goal.value; });
    base.addEventListener('input', () => { making.base = base.value; });
    box.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !making.sent) { e.preventDefault(); e.stopPropagation(); making = null; FS.redraw(); }
      else if (e.key === 'Enter' && e.target.tagName === 'INPUT' && e.target.type !== 'radio' && !e.isComposing) { e.preventDefault(); go.click(); }
    });
    box.append(h, where, field('fa-pj-mk-title', 'Projenin başlığı', title), field('fa-pj-mk-goal', 'Hedef, bir iki cümleyle (kök iş olur)', goal), field('fa-pj-mk-base', 'İşlerin başlayacağı dal', base), keep);
    if (pj.createNote && !making.sent) { const n = el('p', 'fa-pj-note', pj.createNote); n.setAttribute('role', 'alert'); box.append(n); }
    const acts = el('div', 'row fa-pj-askacts');
    const there = !busy && pj.createNote && pj.createExists && (pj.list || []).find((p) => p.id === pj.createExists);
    if (there) {
      const open = button('fa-pj-btn fa-pj-open', 'Projeyi aç', () => { making = null; post({ op: 'projectPick', project: there.id }); FS.redraw(); });
      open.title = there.title || '';
      acts.append(open);
    }
    acts.append(no, go);
    box.append(acts);
    if (busy) { box.setAttribute('aria-busy', 'true'); }
    const was = making;
    setTimeout(() => { if (making === was && !making.sent && !box.contains(document.activeElement)) { box.scrollIntoView({ block: 'nearest' }); (folder ? title : pick).focus({ preventScroll: true }); } }, 0);
    return box;
  }

  /** The project made last, said once it is shown (v2's "… projesi hazır.", or its words for
   * one taken off the list before and back as it was). */
  const madeWords = (c) => c.restored
    ? `Bu klasörde daha önce listeden kaldırılan ${c.title || c.id} projesi vardı: olduğu gibi geri geldi.`
    : `${c.title || c.id} projesi hazır.`;

  /** v2's question before "Projeyi kaldır": the project leaves Faustian's list and nothing is
   *  deleted, unless "Dosyaları da sil" is ticked (its items and their records; never the
   *  code). Yes: `projectRemove {project, files}`, `files` exactly whether it was ticked. */
  async function askRemove(snap, title, post) {
    const S = window.FaustianStates;
    if (!S || !S.confirm) { return; }
    const got = await S.confirm({
      title: `${title} projesi kaldırılsın mı?`,
      text: 'Proje Faustian’ın listesinden çıkar. Klasör ve içindeki kod yerinde kalır; aynı klasörde yeni proje açarsan geri gelir.',
      check: { label: 'Dosyaları da sil', hint: `Projenin öğeleri ve kayıtları ${snap.personal ? '~/.faustian/projects' : '.faustian/project'} içinden silinir. Kod dosyalarına dokunulmaz. Geri alınamaz.` },
      yes: { text: 'Projeyi kaldır', danger: true },
      no: 'Vazgeç',
    });
    if (got) { post({ op: 'projectRemove', project: snap.id, files: got.checked === true }); }
  }

  function screen(pj, post) {
    pj = pj || {};
    const col = el('section', 'panel fa-pj');
    col.setAttribute('aria-label', 'Projeler');
    const bar = el('div', 'fa-pj-bar');
    const h = el('h1', null, 'Projeler');
    const meta = el('span', 'meta ell');
    // design/'s "+" by the title: "Yeni proje".
    const np = button('fa-pj-btn ghost fa-pj-newp', '', () => { making = { title: '', goal: '', base: 'main', personal: false, sent: '' }; FS.redraw(); });
    np.append(icon('plus', 13));
    np.setAttribute('aria-label', 'Yeni proje');
    np.title = 'Yeni proje';
    np.disabled = !!making;
    bar.append(h, np, meta);
    col.append(bar);
    const list = Array.isArray(pj.list) ? pj.list : null;
    if (making) {
      const box = maker(pj, post);
      if (box) { meta.textContent = 'Yeni proje'; col.append(box); return col; }
      np.disabled = false;
    }
    const rn = pj.removeNote;
    if (rn) {
      const n = el('p', rn.ok ? 'fa-pj-made fa-pj-removed' : 'fa-pj-note fa-pj-removed', rn.text);
      n.setAttribute('role', rn.ok ? 'status' : 'alert');
      col.append(n);
    }
    if (pj.created && pj.created.id === pj.pick) {
      const n = el('p', 'fa-pj-made', madeWords(pj.created));
      n.setAttribute('role', 'status');
      col.append(n);
    }
    if (list && list.length > 1) {
      const sel = el('select', 'fa-pj-pick');
      sel.setAttribute('aria-label', 'Proje');
      for (const p of list) { const o = el('option', null, p.title || p.folder || p.id); o.value = p.id; if (p.id === pj.pick) { o.selected = true; } sel.append(o); }
      sel.addEventListener('change', () => post({ op: 'projectPick', project: sel.value }));
      bar.append(el('span', 'grow'), sel);
    }
    if (pj.error && !(pj.snap && list)) {
      col.append(empty('Projeler okunamadı', `Hub projeleri vermedi: ${pj.error}`));
      return col;
    }
    if (!list) { meta.textContent = 'Projeler okunuyor…'; col.append(empty('Projeler okunuyor…', '', true)); return col; }
    if (!list.length) {
      const e = empty('Bu bilgisayarda proje yok', 'Maddeler projenin .faustian/project klasöründe düz dosyalardır; ajanlar ve CLI de okur.');
      e.append(button('fa-pj-btn primary fa-pj-first', 'Yeni proje', () => { making = { title: '', goal: '', base: 'main', personal: false, sent: '' }; FS.redraw(); }));
      col.append(e);
      return col;
    }
    const snap = pj.snap;
    const shown = list.find((p) => p.id === pj.pick) || list[0];
    if (!snap) { meta.textContent = `${shown.title || shown.id} · maddeler okunuyor…`; col.append(empty('Maddeler okunuyor…', '', true)); return col; }
    if (shownProject !== snap.id) { shownProject = snap.id; view = 'all'; picked = null; asking = null; editing = null; adding = null; deleting = null; moving = null; helping = null; }
    const sh = shape(snap);
    const all = sh.phases.flatMap((p) => p.rows).concat(sh.loose, sh.bad);
    // The page's choices changed while drawn (the key it was drawn for is the one before them):
    // drawn once more, after this, for the key to be the new one; else a click back to what was
    // picked before would not draw.
    const before = key();
    // An add or a delete the hub is done with closes; deleted, the item is gone.
    if (adding && settled(adding, adding.parent, pj)) { adding = null; }
    if (deleting && (settled(deleting, deleting.item, pj) || !all.some((it) => it.id === deleting.item))) { deleting = null; }
    // Moved among the items beside it ("Yukarı", "Aşağı"), it stays open for the next step.
    if (moving && (settled(moving, moving.item, pj) || !sh.byId.has(moving.item))) { moving = moving.keep && sh.byId.has(moving.item) ? { item: moving.item, to: moving.to, sent: '' } : null; }
    // The item made last, once read: picked, shown where it is.
    let made = null;
    if (pj.made && pj.made !== madeSeen && sh.byId.has(pj.made)) { madeSeen = pj.made; picked = pj.made; made = pj.made; }
    // A planner or a reviewer answered: started, its chat was shown (the box is done); refused,
    // why in the box, open again.
    if (helping && helping.sent && (pj.startAnswers || 0) > helping.answers) {
      if (pj.note && pj.note.item === helping.item) { helping.sent = ''; } else { helping = null; }
    }
    if (helping && !sh.byId.has(helping.item)) { helping = null; }
    if (key() !== before) { Promise.resolve().then(() => FS.redraw()); }
    // "Yeni madde": under the phase in view, else under the goal. Before it, v2's "Bir ajanla
    // planla" (the goal's) or "Parçala" (the phase's in view): a phase and the goal are no
    // rows, so they have no detail.
    if (sh.rootId) {
      const inPhase = view.startsWith('phase:') ? sh.phases.find((p) => `phase:${p.item.id}` === view) : null;
      const target = inPhase ? inPhase.item : sh.byId.get(sh.rootId);
      if (target) {
        const pl = button('fa-pj-btn ghost fa-pj-plan-agent', inPhase ? 'Parçala' : 'Bir ajanla planla', () => {
          helping = { item: target.id, where: 'list', review: false, account: '', may: false, sent: '', answers: 0 };
          adding = null; deleting = null; FS.redraw();
        });
        pl.disabled = !!pj.writing || !!(helping && helping.where === 'list');
        if (!bar.querySelector('.grow')) { bar.append(el('span', 'grow')); }
        bar.append(pl);
      }
      const b = button('fa-pj-btn fa-pj-new', '', () => { adding = { parent: inPhase ? inPhase.item.id : sh.rootId, where: 'list', value: '', sent: '' }; deleting = null; FS.redraw(); });
      b.append(icon('plus', 13), document.createTextNode('Yeni madde'));
      b.disabled = !!pj.writing || !!(adding && adding.where === 'list');
      if (!bar.querySelector('.grow')) { bar.append(el('span', 'grow')); }
      bar.append(b);
    }
    // v2's "Proje Değişikliklerini İşle": only the project's own files are committed, with a
    // message saying what changed (the hub's `project.commit`); a personal one is kept outside
    // the repository. What it came to is said under the bar.
    if (!snap.personal) {
      const c = button('fa-pj-btn ghost fa-pj-commit', pj.committing ? 'İşleniyor…' : 'Değişiklikleri işle', () => post({ op: 'projectCommit' }));
      c.title = 'Proje değişikliklerini işle: yalnız .faustian/project dosyaları';
      c.setAttribute('aria-label', 'Proje değişikliklerini işle');
      c.disabled = !!pj.committing;
      if (!bar.querySelector('.grow')) { bar.append(el('span', 'grow')); }
      bar.append(c);
    }
    // v2's "Projeyi kaldır", asked first: off Faustian's list only (the hub's `project.forget`),
    // its items and their records deleted too when "Dosyaları da sil" is ticked
    // (`project.delete`); the code in its folder is never touched.
    const title = snap.title || shown.title || snap.id;
    const rm = button('fa-pj-btn ghost fa-pj-remove', '', () => askRemove(snap, title, post));
    rm.append(icon('trash', 13));
    rm.title = 'Projeyi kaldır';
    rm.setAttribute('aria-label', `${title}: Projeyi kaldır`);
    rm.disabled = !!pj.removing;
    if (!bar.querySelector('.grow')) { bar.append(el('span', 'grow')); }
    bar.append(rm);
    const cn = pj.commitNote;
    if (cn && cn.project === snap.id) {
      const n = el('p', cn.ok ? 'fa-pj-made fa-pj-committed' : 'fa-pj-note fa-pj-committed', cn.text);
      n.setAttribute('role', cn.ok ? 'status' : 'alert');
      col.append(n);
    }
    const listAdd = adding && adding.where === 'list' ? adder(sh, pj, post) : null;
    const working = all.filter((it) => !it.error && it.status === 'running').length;
    const review = all.filter((it) => !it.error && it.status === 'toReview').length;
    meta.textContent = [snap.title || shown.title || snap.id, `${all.length} madde`, working ? `${working} çalışıyor` : '', review ? `${review} incelemede` : '', sh.bad.length ? `${sh.bad.length} okunamadı` : ''].filter(Boolean).join(' · ');
    if (!all.length) {
      // design/'s empty project: "Madde ekle".
      const e = empty('Bu projede iş maddesi yok', 'Maddeler projenin .faustian/project klasöründe düz dosyalardır; ajanlar ve CLI de okur. Bir madde ekle.');
      if (listAdd) { e.append(listAdd); } else if (sh.rootId) {
        const b = button('fa-pj-btn primary fa-pj-first', 'Madde ekle', () => { adding = { parent: sh.rootId, where: 'list', value: '', sent: '' }; FS.redraw(); });
        b.disabled = !!pj.writing;
        e.append(b);
      }
      col.append(e);
      return col;
    }
    // The view picked in the tree; one no longer there is "Hepsi".
    const phase = view.startsWith('phase:') ? sh.phases.find((p) => `phase:${p.item.id}` === view) : null;
    const test = (VIEWS.find(([k]) => k === view) || [])[3];
    if (!phase && !test) { view = 'all'; }
    // Made where this view does not show it: "Hepsi".
    if (made && !(phase ? phase.rows : test ? all.filter((it) => !it.error && test(it)) : all).some((it) => it.id === made)) { view = 'all'; return screen(pj, post); }
    let groups;
    if (phase) { groups = [{ title: '', rows: phase.rows }]; }
    else if (test) { groups = [{ title: '', rows: all.filter((it) => !it.error && test(it)) }]; }
    else { groups = [{ title: '', rows: sh.loose }].concat(sh.phases.map((p) => ({ title: p.item.title || p.item.id, item: p.item, rows: p.rows })), [{ title: sh.bad.length ? 'Okunamayanlar' : '', rows: sh.bad }]); }
    groups = groups.filter((g) => g.rows.length);
    const rows = groups.flatMap((g) => g.rows);
    const sel = rows.find((it) => it.id === picked) || rows[0] || null;
    const body = el('div', 'fa-pj-body');
    const main = el('section', 'fa-pj-main');
    main.setAttribute('aria-label', 'Maddeler');
    if (sh.bad.length) {
      const b = el('div', 'fa-pj-banner');
      b.setAttribute('role', 'alert');
      b.append(icon('alert', 14), el('span', null, `${sh.bad.length} madde okunamadı. Gizlenmedi; aşağıda hatasıyla duruyor. Ötekiler etkilenmedi.`));
      main.append(b);
    }
    if (listAdd) { main.append(listAdd); }
    // "Bir ajanla planla" / "Parçala" asked over the list.
    if (helping && helping.where === 'list' && sh.byId.has(helping.item)) { main.append(helper(sh.byId.get(helping.item), sh, pj, post)); }
    // The drafts under the phase in view (a phase is no row, so its detail is here), or in
    // "Hepsi" under the goal (a plan of the whole project), over the list.
    const planned = phase ? phase.item : (view === 'all' && sh.rootId ? sh.byId.get(sh.rootId) : null);
    rowMarks = (planned && pj.plans && pj.plans[planned.id] && pj.plans[planned.id].marks) || {};
    const listPlan = planned ? planner(planned, sh, pj, post) : null;
    if (listPlan) { listPlan.classList.add('fa-pj-goalplan'); main.append(listPlan); }
    const scroll = el('div', 'fa-pj-scroll');
    scroll.append(rows.length ? table(groups, sh, sel && sel.id) : empty('Bu görünümde madde yok', ''));
    main.append(scroll);
    const det = detail(sel, sh, pj, post);
    body.append(tree(sh, all), main, det);
    col.append(body);
    keepScroll(scroll, `${pj.pick || ''}\n${view}`, det, sel ? sel.id : '');
    return col;
  }

  /** Drawn again in the same view (the project read again while an agent works, a choice made),
   *  the list stays where it was scrolled to, and the item's panel too on the same item; another
   *  view or item starts at its top. The drawn ones are still in the page while the new ones are
   *  built; the new ones are put in this same task, so they are scrolled once it is over. */
  function keepScroll(list, listKey, panel, item) {
    const wasList = document.querySelector('#root .fa-pj .fa-pj-scroll');
    const wasPanel = document.querySelector('#root .fa-pj .fa-pj-det');
    list.dataset.at = listKey;
    panel.dataset.at = item;
    const listTop = wasList && wasList.dataset.at === listKey ? wasList.scrollTop : 0;
    const panelTop = wasPanel && item && wasPanel.dataset.at === item ? wasPanel.scrollTop : 0;
    if (!listTop && !panelTop) { return; }
    Promise.resolve().then(() => {
      if (list.isConnected) { list.scrollTop = listTop; }
      if (panel.isConnected) { panel.scrollTop = panelTop; }
    });
  }

  /** The page's own choices: the projects are drawn again when they change (an editor's text
   * is not one: it is not drawn again as it is typed). */
  const key = () => JSON.stringify([view, picked, asking, editing && [editing.item, editing.field, editing.sent],
    adding && [adding.parent, adding.where, adding.sent], deleting, moving && [moving.item, moving.sent],
    making && making.sent, planning && [planning.item, planning.ask, planning.sent],
    helping && [helping.item, helping.where, helping.review, helping.sent], comparing]);

  window.FaustianProjects = { screen, key };
})();
