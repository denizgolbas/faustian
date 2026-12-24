// The Projeler area, as drawn in docs/plans/redesign/4a-proje-agaci.html (Ağaç, the default),
// 4-projeler (Pano), 4b-alt-proje (Harita), 4c-planla, 4d-akis, 4e-kadro and 4f-kadro-sohbet. The
// data is the projects the hub sends (shell/areas/projeler.js); every button is posted there as a
// work item operation. Text only through textContent: nothing from the data becomes markup.
(function () {
  'use strict';
  const F = window.FaustianShell;
  if (!F) { return; }
  const { svg, logo, initials, hhmm } = F;
  const post = (msg) => F.post('projeler', msg);

  // ------------------------------------------------------------------ small parts

  /** h('div', 'cls' | { class, style, title, onclick, ... }, ...children) */
  function h(tag, props, ...kids) {
    const e = document.createElement(tag);
    if (typeof props === 'string') { e.className = props; } else if (props) {
      for (const [k, v] of Object.entries(props)) {
        if (v == null || v === false) { continue; }
        if (k === 'class') { e.className = v; } else if (k === 'style') { e.style.cssText = v; } else if (k.startsWith('on')) { e.addEventListener(k.slice(2), v); } else if (k === 'dataset') { Object.assign(e.dataset, v); } else { e.setAttribute(k, v === true ? '' : String(v)); }
      }
    }
    add(e, kids);
    return e;
  }
  function add(e, kids) {
    for (const k of kids) {
      if (k == null || k === false) { continue; }
      if (Array.isArray(k)) { add(e, k); } else if (k instanceof Node) { e.append(k); } else { e.append(document.createTextNode(String(k))); }
    }
  }
  const s = (cls, ...kids) => h('span', cls, ...kids);
  const d = (cls, ...kids) => h('div', cls, ...kids);
  const b = (text) => h('b', null, text);
  function btn(text, cls, onClick, title) {
    const e = h('button', { class: `btn ${cls || ''}`.trim(), type: 'button', title }, text);
    if (onClick) { e.addEventListener('click', (ev) => { ev.stopPropagation(); onClick(e); }); }
    return e;
  }

  const ICONS = {
    tree: [['rect', { x: 3, y: 3, width: 6, height: 5, rx: 1 }], ['rect', { x: 13, y: 10, width: 8, height: 5, rx: 1 }], ['rect', { x: 13, y: 17, width: 8, height: 5, rx: 1 }], ['path', { d: 'M6 8v12h7M6 12h7' }]],
    board: [['rect', { x: 3, y: 3, width: 5, height: 18, rx: 1 }], ['rect', { x: 10, y: 3, width: 5, height: 12, rx: 1 }], ['rect', { x: 17, y: 3, width: 4, height: 15, rx: 1 }]],
    map: [['circle', { cx: 5, cy: 6, r: 2.5 }], ['circle', { cx: 5, cy: 18, r: 2.5 }], ['circle', { cx: 19, cy: 12, r: 2.5 }], ['path', { d: 'M7.5 6c6 0 6 6 9 6M7.5 18c6 0 6-6 9-6' }]],
    seq: [['rect', { x: 2, y: 9, width: 5, height: 6, rx: 1 }], ['rect', { x: 17, y: 9, width: 5, height: 6, rx: 1 }], ['path', { d: 'M8 12h7M12.5 9.5 15 12l-2.5 2.5' }]],
    par: [['path', { d: 'M3 5h14M3 12h14M3 19h14' }], ['path', { d: 'M17 3l3 2-3 2M17 10l3 2-3 2M17 17l3 2-3 2' }]],
    staff: [['circle', { cx: 9, cy: 8, r: 3.5 }], ['path', { d: 'M2.5 20c.8-3.6 3.4-5.5 6.5-5.5s5.7 1.9 6.5 5.5' }], ['path', { d: 'M16 4.5a3.5 3.5 0 0 1 0 7M18 14.8c2 .8 3.2 2.5 3.6 5.2' }]],
    lock: [['rect', { x: 5, y: 11, width: 14, height: 10, rx: 2 }], ['path', { d: 'M8 11V7a4 4 0 0 1 8 0v4' }]],
    branch: [['line', { x1: 6, y1: 3, x2: 6, y2: 15 }], ['circle', { cx: 18, cy: 6, r: 3 }], ['circle', { cx: 6, cy: 18, r: 3 }], ['path', { d: 'M18 9a9 9 0 0 1-9 9' }]],
    pr: [['circle', { cx: 6, cy: 6, r: 3 }], ['circle', { cx: 18, cy: 18, r: 3 }], ['line', { x1: 6, y1: 9, x2: 6, y2: 21 }], ['path', { d: 'M13 6h3a2 2 0 0 1 2 2v7' }]],
    grip: [['circle', { cx: 9, cy: 6, r: 1.2 }], ['circle', { cx: 15, cy: 6, r: 1.2 }], ['circle', { cx: 9, cy: 12, r: 1.2 }], ['circle', { cx: 15, cy: 12, r: 1.2 }], ['circle', { cx: 9, cy: 18, r: 1.2 }], ['circle', { cx: 15, cy: 18, r: 1.2 }]],
    mon: [['rect', { x: 2, y: 3, width: 20, height: 14, rx: 2 }], ['line', { x1: 8, y1: 21, x2: 16, y2: 21 }], ['line', { x1: 12, y1: 17, x2: 12, y2: 21 }]],
    trash: [['path', { d: 'M4 7h16' }], ['path', { d: 'M9 7V4h6v3' }], ['path', { d: 'M6 7l1 13h10l1-13' }]],
  };
  function icon(name, cls) {
    const parts = (ICONS[name] || []).map(([tag, attrs]) => svg(tag, attrs));
    return svg('svg', { class: cls || 'ic', viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.8, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }, parts);
  }
  const arrow = () => svg('svg', { viewBox: '0 0 26 12', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.8, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }, [svg('path', { d: 'M1 6h22M18 1.5 23 6l-5 4.5' })]);
  const varrow = () => svg('svg', { viewBox: '0 0 10 14', width: 10, height: 14, fill: 'none', stroke: 'currentColor', 'stroke-width': 1.6, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }, [svg('path', { d: 'M5 1v11M1.5 8.5 5 12l3.5-3.5' })]);

  // ------------------------------------------------------------------ the data, indexed

  let D = null; // the provider's data
  let P = null; // the selected project, indexed
  // Akış and Harita draw the plan as it runs: draft items (a plan not yet accepted) stay out of them.
  let hideDrafts = false;
  const byOrder = (a, b) => (a.order < b.order ? -1 : a.order > b.order ? 1 : a.id < b.id ? -1 : 1);

  function indexProject(p) {
    const byId = new Map(p.items.map((i) => [i.id, i]));
    const kids = new Map();
    for (const it of p.items) {
      if (it.id === p.rootId) { continue; }
      const parent = it.parent && byId.has(it.parent) ? it.parent : p.rootId;
      if (!kids.has(parent)) { kids.set(parent, []); }
      kids.get(parent).push(it);
    }
    for (const l of kids.values()) { l.sort(byOrder); }
    const children = (id, withDropped) => (kids.get(id) || []).filter((c) => (withDropped || c.status !== 'dropped') && !(hideDrafts && c.draft));
    const root = byId.get(p.rootId) || { id: p.rootId, title: p.title, status: 'todo', number: '', progress: null, blockedBy: [], blocked: [], criteria: [], runtime: null };
    const ancestors = (id) => { const out = []; let at = byId.get(id); const seen = new Set(); while (at && at.parent && byId.has(at.parent) && !seen.has(at.parent)) { seen.add(at.parent); at = byId.get(at.parent); out.unshift(at); } return out; };
    const under = (id) => { const out = []; const walk = (x) => { for (const c of children(x)) { out.push(c); walk(c.id); } }; walk(id); return out; };
    return { ...p, byId, children, root, ancestors, under };
  }

  const leaves = (id) => P.under(id).filter((x) => !P.children(x.id).length);
  const isLeaf = (it) => !P.children(it.id).length;
  const ready = (it) => isLeaf(it) && it.status === 'todo' && !it.draft && !(it.blocked || []).length && it.id !== P.rootId && !it.error;
  const lastChat = (it, role = 'worker') => { const l = ((it.runtime && it.runtime.chats) || []).filter((c) => c.role === role); return l[l.length - 1] || null; };
  const liveOf = (chat) => (chat && D.chats[chat.sessionId]) || null;
  // Closed by itself when the item's work was finished (faustian.projects.closeFinishedChats), and not open again.
  const closedChat = (chat) => !!(chat && chat.closed && !chat.live && !liveOf(chat));
  const accountOf = (id) => D.accounts.find((a) => a.id === id) || null;
  const pctOf = (it) => { const pr = it.progress; if (!pr) { return 0; } if (pr.leaves) { return Math.round((pr.bar.accepted / pr.leaves) * 100); } return it.status === 'accepted' ? 100 : 0; };
  const numText = (it) => it.number || '';
  const prNum = (url) => { const m = /\/(\d+)\/?$/.exec(url || ''); return m ? `#${m[1]}` : 'PR'; };
  const tail = (x) => { const v = String(x || ''); const i = v.lastIndexOf('/'); return i >= 0 ? `…/${v.slice(i + 1)}` : v; };

  /** Sırayla when a child waits for a sibling, Birlikte when two or more start together. */
  function modeOf(it) {
    const kids = P.children(it.id);
    if (kids.length < 2) { return null; }
    const ids = new Set(kids.map((k) => k.id));
    return kids.some((k) => (k.blockedBy || []).some((x) => ids.has(x))) ? 'seq' : 'par';
  }
  function modeChip(mode, withIcon) {
    if (!mode) { return document.createTextNode(''); }
    return s(`md ${mode}`, withIcon ? icon(mode) : null, mode === 'seq' ? (withIcon ? 'Sırayla' : '→ Sırayla') : (withIcon ? 'Birlikte' : '⇉ Birlikte'));
  }

  /** The bar of 4a: accepted, to review, running, needs you, todo, as shares of the leaves. */
  function shares(it) {
    const pr = it.progress || { bar: { accepted: 0, review: 0, running: 0, todo: 0 }, leaves: 0, needYou: 0 };
    // The goal is no work of its own: a project without items counts none, not "1 yapılacak".
    if (!pr.leaves && it.id === P.rootId) { return { n: 0, ok: 0, rv: 0, rn: 0, yu: 0, td: 0 }; }
    const n = pr.leaves || (isLeaf(it) ? 1 : 0);
    const bar = pr.leaves ? pr.bar : { accepted: it.status === 'accepted' ? 1 : 0, review: ['done', 'toReview'].includes(it.status) ? 1 : 0, running: ['running', 'reopened'].includes(it.status) ? 1 : 0, todo: it.status === 'todo' ? 1 : 0 };
    const you = Math.min(pr.needYou || (it.needsYou ? 1 : 0), bar.running + bar.todo);
    const youRun = Math.min(you, bar.running);
    return { n, ok: bar.accepted, rv: bar.review, rn: bar.running - youRun, yu: you, td: Math.max(0, bar.todo - (you - youRun)) };
  }
  function ruBar(it, style) {
    const sh = shares(it);
    const w = (v) => (sh.n ? `width:${((v / sh.n) * 100).toFixed(1)}%` : 'width:0');
    const e = d('ru');
    if (style) { e.style.cssText = style; }
    if (sh.ok) { e.append(h('i', { class: 'ok', style: w(sh.ok) })); }
    if (sh.rv) { e.append(h('i', { class: 'rv', style: w(sh.rv) })); }
    if (sh.rn) { e.append(h('i', { class: 'rn', style: w(sh.rn) })); }
    if (sh.yu) { e.append(h('i', { class: 'yu', style: w(sh.yu) })); }
    if (sh.td || !sh.n) { e.append(h('i', { class: 'td' })); }
    return e;
  }
  function conic(it) {
    const sh = shares(it);
    if (!sh.n) { return 'var(--bg4)'; }
    const parts = [];
    let at = 0;
    for (const [k, color] of [['ok', '--ok'], ['rv', '--a-violet'], ['rn', '--ember'], ['yu', '--wait']]) {
      if (!sh[k]) { continue; }
      at += (sh[k] / sh.n) * 100;
      parts.push(`var(${color}) 0 ${at.toFixed(1)}%`);
    }
    parts.push('var(--bg4) 0');
    return `conic-gradient(${parts.join(', ')})`;
  }
  const bigring = (it, cls) => { const e = h('div', { class: cls || 'bigring', style: `background:${conic(it)}` }); e.append(b(pctOf(it))); return e; };
  const pring = (it) => h('span', { class: 'pring', style: `background:${conic(it)}` });

  /** Status pill: what the item is doing, in the words of 4a. */
  function statusOf(it) {
    if (it.error) { return ['lock', 'Okunamıyor']; }
    if (it.needsYou) { return ['you', 'Seni bekliyor']; }
    if (it.status === 'running') { return ['run', 'Çalışıyor']; }
    if (it.status === 'reopened') { return ['run', 'Yeniden açıldı']; }
    if (it.status === 'done' || it.status === 'toReview') { return ['rev', 'İncelemede']; }
    if (it.status === 'accepted') { return ['ok', 'Kabul']; }
    if (it.status === 'dropped') { return ['drop', 'Bırakıldı']; }
    if (it.draft) { return ['draft', 'Taslak']; }
    if ((it.blocked || []).length) { return ['lock', `${it.blocked.map((id) => numText(P.byId.get(id) || {}) || '?').slice(0, 2).join(', ')} bekleniyor`]; }
    return ['todo', 'Yapılacak'];
  }
  function pill(it, style) {
    const [cls, text] = statusOf(it);
    const e = s(`st ${cls}`, cls === 'lock' ? icon('lock') : h('i'), text);
    if (style) { e.style.cssText = style; }
    return e;
  }

  /** The agents working under an item: the last worker chat of each item, newest first. */
  function agentsUnder(it) {
    const list = [it, ...P.under(it.id)].map((x) => lastChat(x)).filter(Boolean).filter((c) => !c.ended || liveOf(c));
    const seen = new Set();
    return list.sort((a, b2) => (b2.started || 0) - (a.started || 0)).filter((c) => { const k = c.nickname || c.sessionId; if (seen.has(k)) { return false; } seen.add(k); return true; });
  }
  function colorOf(chat) {
    const live = liveOf(chat);
    if (live && live.color) { return live.color; }
    const acc = chat && accountOf(chat.account);
    return acc ? acc.color : 'var(--a-violet)';
  }
  /** The drawn plus of states.js (the fullwidth plus has no glyph in a plain Linux's fonts), or a plain "+". */
  const plusIcon = () => (window.FaustianStates && window.FaustianStates.icon('plus', 14)) || '+';
  function av(chat, size, withTool) {
    const e = d(`av ${size || 'xs'}`, initials(chat.nickname || '?'));
    e.style.setProperty('--c', colorOf(chat));
    e.title = chat.nickname || '';
    if (withTool) {
      const acc = accountOf(chat.account);
      const live = liveOf(chat);
      const tool = (live && (live.logo || live.tool)) || (acc && acc.tool);
      if (tool) { const t = s('tool'); t.append(logo(tool)); e.append(t); }
    }
    return e;
  }
  const avs = (chats, max = 3) => { const e = s('avs'); for (const c of chats.slice(0, max)) { e.append(av(c, 'xs')); } return e; };

  const act = (name, it, extra) => post({ op: 'act', name, project: P.id, item: it ? it.id : P.rootId, ...(extra || {}) });
  const ui = (patch) => post({ op: 'ui', ...patch });
  const focus = () => P.byId.get(D.sel.node) || P.root;
  const selected = () => (D.sel.item && P.byId.get(D.sel.item)) || null;

  // ------------------------------------------------------------------ inputs that survive a redraw

  const texts = new Map(); // keep key -> text typed
  const scrolls = new Map(); // scroll key -> scrollTop
  const toggled = new Map(); // item id -> open or not, as the user set it
  const unchecked = new Set(); // ready items the user took out of "Başlamaya hazır"
  const picked = new Map(); // item id -> account id chosen for it
  let rightTab = 'mcp';

  function keepScroll(e, key) {
    e.dataset.scroll = key;
    e.addEventListener('scroll', () => scrolls.set(key, e.scrollTop), { passive: true });
    return e;
  }
  function field(tag, key, props) {
    const e = h(tag, { ...props, dataset: { keep: key } });
    e.value = texts.get(key) || '';
    e.addEventListener('input', () => texts.set(key, e.value));
    return e;
  }
  /** After the page is replaced: the scroll positions and the focused field come back. */
  function restore(activeKey, caret) {
    requestAnimationFrame(() => {
      for (const e of document.querySelectorAll('[data-scroll]')) { const v = scrolls.get(e.dataset.scroll); if (v) { e.scrollTop = v; } }
      if (activeKey) {
        const e = document.querySelector(`[data-keep="${CSS.escape(activeKey)}"]`);
        if (e) { e.focus(); try { e.setSelectionRange(caret, caret); } catch { /* not a text field */ } }
      }
    });
  }

  // ------------------------------------------------------------------ shared columns

  const VIEW_TABS = [['agac', 'Ağaç', 'tree'], ['akis', 'Akış', 'seq'], ['kadro', 'Kadro', 'staff'], ['harita', 'Harita', 'map'], ['pano', 'Pano', 'board']];
  function views(on) {
    const e = s('views');
    for (const [v, label, ic] of VIEW_TABS) {
      const a = h('a', { class: v === on ? 'on' : '', onclick: () => ui({ view: v }) }, icon(ic), label);
      e.append(a);
    }
    return e;
  }
  function crumb(it, withSelf, patch) {
    const e = d('crumb');
    const chain = it.id === P.rootId ? [] : [P.root, ...P.ancestors(it.id).filter((x) => x.id !== P.rootId)];
    if (withSelf) { chain.push(it); }
    chain.forEach((x, i) => {
      const a = h('a', { onclick: () => ui({ node: x.id, ...(patch || {}) }) }, x.id === P.rootId ? P.title : (i === chain.length - 1 && withSelf ? numText(x) || x.title : x.title));
      e.append(a, ' › ');
    });
    if (!chain.length) { e.append(`${P.title} ›`); }
    return e;
  }

  /**
   * Projeyi kaldır: asked here first. The project leaves Faustian's list and nothing is deleted,
   * unless the user ticks "Dosyaları da sil" (its items and their logs; never the code).
   */
  async function askRemove(p0) {
    const got = await F.states.confirm({
      title: `${p0.title} projesi kaldırılsın mı?`,
      text: 'Proje Faustian’ın listesinden çıkar. Klasör ve içindeki kod yerinde kalır; aynı klasörde yeni proje açarsan geri gelir.',
      check: { label: 'Dosyaları da sil', hint: `Projenin öğeleri ve kayıtları ${p0.personal ? '~/.faustian/projects' : '.faustian/project'} içinden silinir. Kod dosyalarına dokunulmaz. Geri alınamaz.` },
      yes: { text: 'Projeyi kaldır', danger: true },
      no: 'Vazgeç',
    });
    if (got) { post({ op: 'removeProject', project: p0.id, files: got.checked === true }); }
  }
  /** The small button on a project's row that asks to remove it. */
  function removeBtn(p0) {
    return h('button', { class: 'rm', type: 'button', title: 'Projeyi kaldır', 'aria-label': `${p0.title}: Projeyi kaldır`, onclick: (e) => { e.stopPropagation(); askRemove(p0); } }, icon('trash'));
  }

  /** Left column of 4a and 4b: projects, and the sub-projects of the selected one. */
  function pnav() {
    const nav = h('aside', 'panel pnav');
    keepScroll(nav, 'pnav');
    nav.append(d('hd', s('h-label grow', 'Projeler'), h('button', { class: 'add', type: 'button', title: 'Yeni proje', onclick: () => post({ op: 'newProject' }) }, plusIcon())));
    const fid = focus().id;
    const chainIds = new Set([...P.ancestors(fid).map((x) => x.id), fid]);
    D.projects.forEach((p0, n) => {
      const on = p0.id === P.id;
      const q = on ? P : indexProject(p0);
      const subs = q.children(q.rootId);
      const count = q.items.filter((x) => x.id !== q.rootId && x.status !== 'dropped').length;
      // A child with no children of its own is an item, not a sub-project.
      const groups = subs.filter((x) => q.children(x.id).length).length;
      const line = groups ? `${groups} alt proje · ${count} öğe` : `${count} öğe`;
      if (n && !on && nav.lastChild && nav.lastChild.classList.contains('sp')) { nav.append(d('gap')); }
      const row = d(`pj-p clk${on && fid === q.rootId ? ' on' : ''}`, (() => { const saved = P; P = q; const r = bigring(q.root); P = saved; return r; })(), d('grow', d('nm', p0.title), d('s', line)), removeBtn(p0));
      if (on && fid !== q.rootId) { row.classList.add('on'); row.style.background = 'transparent'; row.style.boxShadow = 'none'; }
      row.addEventListener('click', () => ui({ project: p0.id, node: on ? q.rootId : '', item: '' }));
      nav.append(row);
      if (!on) { return; }
      for (const sub of subs) {
        nav.append(spRow(sub, 1, chainIds.has(sub.id) && fid === sub.id));
        if (chainIds.has(sub.id)) {
          for (const sub2 of P.children(sub.id).filter((x) => !isLeaf(x) || chainIds.has(sub.id))) { nav.append(spRow(sub2, 2, fid === sub2.id)); }
        }
      }
      if (subs.length) { nav.append(d('gap')); }
    });
    if (!D.projects.length) { nav.append(d('pj-empty', 'Henüz proje yok. + ile bir klasörden proje başlat.')); }
    return nav;
  }
  function spRow(it, depth, on) {
    const pr = it.progress || {};
    const c = s('c');
    if (pr.needYou || it.needsYou) { c.append(s('bub you', pr.needYou || 1)); }
    if (pr.toReview || ['done', 'toReview'].includes(it.status)) { c.append(s('bub rev', pr.toReview || 1)); }
    if (!c.childNodes.length && pr.bar && pr.bar.running) { c.append(s('bub run', pr.bar.running)); }
    const row = d(`sp clk${depth > 1 ? ' d2' : ''}${on ? ' on' : ''}`, pring(it), s('t', it.title), c);
    row.addEventListener('click', () => ui({ node: it.id, item: '' }));
    return row;
  }

  /** Left column of 4-projeler: the projects, the sub-projects of the selected one as plain lines. */
  function plist() {
    const nav = h('aside', 'panel plist');
    nav.append(d('row', s('h-label grow', 'Projeler'), h('button', { class: 'btn ghost sm', type: 'button', title: 'Yeni proje', 'aria-label': 'Yeni proje', onclick: () => post({ op: 'newProject' }) }, plusIcon())));
    nav.firstChild.style.padding = '2px 10px 10px';
    const fid = focus().id;
    for (const p0 of D.projects) {
      const on = p0.id === P.id;
      const q = on ? P : indexProject(p0);
      const agents = new Set(q.items.flatMap((x) => ((x.runtime && x.runtime.chats) || []).filter((c) => c.role === 'worker' && !c.ended).map((c) => c.nickname)));
      const openCount = q.items.filter((x) => x.id !== q.rootId && !['accepted', 'dropped'].includes(x.status) && !q.children(x.id).length).length;
      const saved = P; P = q; const ring = bigring(q.root, 'bigring'); P = saved;
      const row = d(`pj-p clk${on ? ' on' : ''}`, ring, d('grow', d('nm', p0.title), d('s', `${agents.size} ajan · ${openCount} açık`)), removeBtn(p0));
      row.addEventListener('click', () => ui({ project: p0.id, node: on ? q.rootId : '', item: '' }));
      nav.append(row);
      if (on) {
        const sub = d('sub');
        for (const x of P.children(P.rootId)) { const l = d(x.id === fid ? 'on clk' : 'clk', x.title); l.addEventListener('click', () => ui({ node: x.id, item: '' })); sub.append(l); }
        if (sub.childNodes.length) { nav.append(sub); }
      }
    }
    return nav;
  }

  /** "Seni bekliyor" for one item: a permission card, a question, or the chat that waits. */
  function waitCard(it) {
    const chat = lastChat(it);
    const live = ((it.runtime && it.runtime.chats) || []).map((c) => liveOf(c)).find((x) => x && x.ask);
    const q = d('q you');
    q.append(d('t', s('num', numText(it)), h('b', { class: 'grow', style: 'font-weight:500' }, it.title), chat ? av(chat, 'xs') : null));
    const toChat = () => post({ op: 'openChat', project: P.id, item: it.id, role: 'worker' });
    if (live && live.ask) {
      const dd = d('d', `${live.ask.title}${live.ask.detail ? ': ' : ''}`);
      if (live.ask.detail) { dd.append(s('mono', live.ask.detail)); }
      q.append(dd, d('row', btn('İzin ver', 'sm primary', (e) => { e.disabled = true; post({ op: 'decide', project: P.id, item: it.id, kind: 'allow_once' }); }), btn('Hep', 'sm', (e) => { e.disabled = true; post({ op: 'decide', project: P.id, item: it.id, kind: 'allow_always' }); }), btn('Sohbet →', 'sm ghost', toChat)));
    } else if (it.runtime && it.runtime.question) {
      q.append(d('d', it.runtime.question.text));
      const key = `ans-${it.id}`;
      const input = field('input', key, { placeholder: 'Cevabın…', type: 'text' });
      const send = () => { const v = (texts.get(key) || '').trim(); if (!v) { return; } texts.delete(key); act('answer', it, { text: v }); };
      input.addEventListener('keydown', (e) => { if (e.key === 'Enter') { send(); } });
      q.append(d('ans', input), d('row', btn('Cevapla', 'sm primary', send), btn('Sohbet →', 'sm ghost', toChat)));
    } else {
      q.append(d('d', 'Ajanın sohbeti seni bekliyor.'), d('row', btn('Sohbet →', 'sm', toChat)));
    }
    return q;
  }

  function reviewCard(it) {
    const q = d('q');
    const head = d('t clk', s('num', numText(it)), h('b', { class: 'grow', style: 'font-weight:500' }, it.title));
    if (it.pr) { head.append(s('faint', prNum(it.pr))); }
    head.addEventListener('click', () => openReview(it));
    q.append(head);
    if (it.criteria && it.criteria.length) {
      const c = d('crit');
      for (const k of it.criteria.slice(0, 4)) { c.append(s(k.done ? '' : 'open', `${k.done ? '✓' : '○'} ${k.text.length > 40 ? `${k.text.slice(0, 38)}…` : k.text}`)); }
      if (it.criteria.length > 1) { c.append(s(it.criteria.every((k) => k.done) ? '' : 'open', `${it.criteria.filter((k) => k.done).length}/${it.criteria.length}`)); }
      q.append(c);
    }
    const reviewer = lastChat(it, 'reviewer');
    const row = d('row');
    if (!it.criteria || !it.criteria.length) { row.style.marginTop = '8px'; }
    if (reviewer) {
      row.append(h('span', { class: 'faint grow', style: 'font-size:11.5px' }, `İnceleyen: ${reviewer.nickname || 'ajan'}`), btn('İncele', 'sm', () => openReview(it)), btn('Kabul et', 'sm primary', (e) => { e.disabled = true; act('accept', it); }));
    } else {
      row.append(h('span', { class: 'faint grow', style: 'font-size:11.5px' }, 'Henüz incelenmedi'), btn('İncele', 'sm ghost', () => openReview(it)), btn('İnceleyen ajan başlat', 'sm', () => act('askReviewer', it)));
    }
    q.append(row);
    return q;
  }

  /** Right column of 4a: what waits for the user, the review queue, and starting what is ready. */
  function queueColumn() {
    const col = h('aside', 'panel rp2');
    const all = P.items.filter((x) => x.id !== P.rootId && !x.error);
    const waits = all.filter((x) => x.needsYou && (isLeaf(x) || (x.runtime && x.runtime.question)));
    const reviews = all.filter((x) => x.status === 'done' || x.status === 'toReview');
    const list = keepScroll(d('list'), 'queue');
    list.append(d('sec2', s('dot wait'), h('b', { class: 'grow', style: 'font-weight:600' }, 'Seni bekliyor'), s('faint', waits.length)));
    if (!waits.length) { list.append(d('none', 'Şu an seni bekleyen bir öğe yok.')); }
    for (const it of waits) { list.append(waitCard(it)); }
    const sec = d('sec2', h('span', { class: 'dot', style: 'background:var(--a-violet)' }), h('b', { class: 'grow', style: 'font-weight:600' }, 'İnceleme kuyruğu'), s('faint', reviews.length));
    sec.style.marginTop = '4px';
    list.append(sec);
    if (!reviews.length) { list.append(d('none', 'İncelenecek öğe yok.')); }
    for (const it of reviews) { list.append(reviewCard(it)); }
    col.append(list);
    const rd = P.under(focus().id).filter(ready);
    const go = btn('', '', () => post({ op: 'startMany', project: P.id, items: rd.map((x) => ({ item: x.id })) }));
    go.style.cssText = 'width:100%;justify-content:center';
    go.append(s('ember', '▶'), `Hazır olanları başlat · ${rd.length} öğe`);
    go.disabled = !rd.length;
    col.append(d('foot', go));
    return col;
  }

  function headTools(view, primaryLabel) {
    const f = focus();
    const plan = btn('', '', () => post({ op: 'plan', project: P.id, item: f.id }));
    plan.append(s('ember', '✦'), 'Planla');
    const plus = btn(primaryLabel, view === 'agac' ? 'primary' : '', () => act('addChild', f));
    return d('tools', views(view), plan, plus);
  }

  /** "14 kabul · 5 incelemede …" and the agents, accounts and worktrees under the item. */
  function legend(it, extraRight, readyText) {
    const sh = shares(it);
    const lg = d('pj-legend');
    const item = (color, text) => s(null, h('i', { style: `background:var(${color})` }), text);
    lg.append(item('--ok', `${sh.ok} kabul`), item('--a-violet', `${sh.rv} incelemede`), item('--ember', `${sh.rn} çalışıyor`), item('--wait', `${sh.yu} seni bekliyor`), item('--chart-track', readyText || `${sh.td} yapılacak`));
    if (extraRight) { lg.append(s('grow'), s(null, extraRight)); }
    return lg;
  }
  function crewText(it) {
    const chats = [it, ...P.under(it.id)].flatMap((x) => ((x.runtime && x.runtime.chats) || []).filter((c) => !c.ended || liveOf(c)));
    const agents = new Set(chats.map((c) => c.nickname || c.sessionId));
    const accounts = new Set(chats.map((c) => c.account).filter(Boolean));
    const trees = new Set([it, ...P.under(it.id)].map((x) => x.runtime && x.runtime.worktree).filter(Boolean));
    return `${agents.size} ajan · ${accounts.size} hesap · ${trees.size} worktree`;
  }

  // ------------------------------------------------------------------ Ağaç (4a)

  // A big tree opens only where something needs a look: the first sub-project with such an item,
  // and inside it the parts that hold one. A small tree opens two levels.
  let openFirst = null;
  const needsLook = (it) => P.under(it.id).some((x) => x.needsYou || ['done', 'toReview'].includes(x.status));
  function isOpen(it, depth) {
    if (toggled.has(it.id)) { return toggled.get(it.id); }
    if (!openFirst) { return depth < 2; }
    return depth === 1 ? it.id === openFirst : needsLook(it);
  }

  function treeRow(it, depth) {
    const kids = P.children(it.id);
    const par = kids.length > 0;
    const row = d(`tr clk${par ? ' par' : ''}${depth === 1 ? ' l1' : ''}${D.sel.item === it.id ? ' on' : ''}${it.status === 'dropped' || (!par && (it.blocked || []).length && it.status === 'todo') ? ' dim' : ''}`);
    const ti = d('ti');
    for (let n = 1; n < depth; n++) { ti.append(s('gd')); }
    const open = par && isOpen(it, depth);
    const tw = s(`tw${par ? ' can' : ''}`, par ? (open ? '▾' : '▸') : '');
    if (par) { tw.addEventListener('click', (e) => { e.stopPropagation(); toggled.set(it.id, !open); draw(); }); }
    ti.append(tw, s('num', numText(it)), s('tx', it.title));
    ti.append(modeChip(modeOf(it)));
    if (it.draft && par) { ti.append(s('st draft', 'Taslak')); }
    for (const f of (it.flags || []).slice(0, 2)) { ti.append(s(/limit|block|risk/i.test(f) ? 'flag' : 'flag soft', f)); }
    row.append(ti);
    const chat = lastChat(it);
    if (par) {
      const pr = it.progress || { done: 0, total: kids.length };
      const st = d('row', s('cnt', `${pr.done}/${pr.total}`));
      if (pr.needYou) { st.append(s('bub you', pr.needYou)); }
      if (pr.toReview) { st.append(s('bub rev', pr.toReview)); }
      if (!pr.needYou && !pr.toReview && pr.bar && pr.bar.running) { st.append(s('bub run', pr.bar.running)); }
      row.append(st, ruBar(it), avs(agentsUnder(it)), s(`br${it.branch ? '' : ' faint'}`, it.branch ? tail(it.branch) : 'henüz dal yok'));
    } else {
      row.append(pill(it), leafHint(it), chat ? av(chat, 'xs') : s(''), s('br', it.status === 'accepted' && it.branch ? `↳ ${tail(it.branch)}` : tail(it.branch || (it.runtime && it.runtime.worktree) || '')));
    }
    const hov = d('hov');
    if (ready(it)) { hov.append(btn('Başlat', 'sm', () => act('start', it))); }
    if (!par && ['running', 'reopened'].includes(it.status) && chat) { hov.append(btn('Sohbet', 'sm', () => post({ op: 'openChat', project: P.id, item: it.id, role: 'worker' }))); }
    if (!par && ['done', 'toReview'].includes(it.status)) { hov.append(btn('İncele', 'sm', () => openReview(it))); }
    if (!par && closedChat(chat)) { hov.append(btn('Sohbeti aç', 'sm', () => post({ op: 'openChat', project: P.id, item: it.id, role: 'worker' }), 'İşi bitince kapanan sohbeti kaldığı yerden aç')); }
    if (par) { hov.append(btn('Aç', 'sm', () => ui({ node: it.id, item: '' }))); }
    hov.append(btn('…', 'sm ghost', () => act('open', it), 'Öğenin sayfası'));
    row.append(hov);
    row.addEventListener('click', () => ui({ item: D.sel.item === it.id ? '' : it.id }));
    row.addEventListener('dblclick', () => (par ? ui({ node: it.id, item: '' }) : act('open', it)));
    return row;
  }
  function leafHint(it) {
    const e = s('hint');
    const live = ((it.runtime && it.runtime.chats) || []).map((c) => liveOf(c)).find((x) => x && (x.ask || x.live));
    if (it.needsYou && it.runtime && it.runtime.question) { e.textContent = `soru: ${it.runtime.question.text}`; }
    else if (live && live.ask) { e.textContent = `izin: ${live.ask.title}`; }
    else if (['running', 'reopened'].includes(it.status) && live && live.live) { e.textContent = live.live.what; }
    else if (['done', 'toReview'].includes(it.status)) {
      if (it.pr) { e.append(icon('pr'), prNum(it.pr)); }
      if (it.criteria && it.criteria.length) { e.append(`${it.pr ? ' · ' : ''}${it.criteria.filter((c) => c.done).length}/${it.criteria.length} ölçüt`); }
      if (closedChat(lastChat(it))) { e.append(`${e.childNodes.length ? ' · ' : ''}sohbet kapandı`); }
    }
    return e;
  }

  function agac() {
    const f = focus();
    const cen = h('section', 'panel cen');
    const ph = d('ph');
    const isRoot = f.id === P.rootId;
    const titleBox = d('grow');
    if (!isRoot) { titleBox.append(crumb(f)); }
    titleBox.append(h('h1', null, isRoot ? P.title : f.title));
    const goal = d('goal');
    const desc = (f.description || '').split('\n').find((l) => l.trim()) || '';
    if (desc) { goal.append(desc); }
    if (isRoot) {
      goal.append(`${desc ? ' · ' : ''}ana dal `, s('mono', P.baseBranch));
      const m = modeOf(f);
      if (m) { goal.append(' · alt projeler ', modeChip(m), ' başlar'); goal.lastChild.previousSibling.style.verticalAlign = '1px'; }
      if (P.branching === 'nested' && P.children(f.id).length) { goal.append(', her biri kendi dalında'); }
    } else if (f.branch) { goal.append(`${desc ? ' · ' : ''}dal `, s('mono', f.branch)); }
    titleBox.append(goal);
    ph.append(d('row', titleBox, headTools('agac', isRoot ? '+ Alt proje' : '+ Öğe')));
    ph.firstChild.style.alignItems = 'flex-start';
    ph.append(ruBar(f, 'margin-top:12px'), legend(f, crewText(f)));
    cen.append(ph);
    const subs = P.children(f.id).filter((x) => !isLeaf(x));
    if (subs.length) {
      const grid = d('subs');
      for (const x of subs.slice(0, 8)) {
        const pr = x.progress || {};
        const ft = d('f', avs(agentsUnder(x)), s('grow', x.pr ? prNum(x.pr) : ''));
        if (pr.needYou) { ft.append(s('bub you', pr.needYou)); }
        if (pr.toReview) { ft.append(s('bub rev', pr.toReview)); }
        const card = d(`sc clk${D.sel.item === x.id ? ' on' : ''}`, d('t', bigring(x), h('b', { class: 'grow' }, x.title)), ruBar(x), ft);
        card.addEventListener('click', () => ui({ node: x.id, item: '' }));
        grid.append(card);
      }
      cen.append(grid);
    }
    cen.append(d('tr-head', s(null, 'Öğe'), s(null, 'Durum'), s(null, 'İlerleme'), s(null, 'Ajan'), s(null, 'Dal')));
    const body = keepScroll(d('pj-scroll'), `tree-${f.id}`);
    body.style.flex = '1';
    const top = P.children(f.id, true);
    openFirst = P.under(f.id).length > 14 ? ((top.find(needsLook) || top.find((x) => P.children(x.id).length)) || {}).id || null : null;
    const walk = (id, depth) => { for (const c of P.children(id, true)) { body.append(treeRow(c, depth)); if (P.children(c.id).length && isOpen(c, depth)) { walk(c.id, depth + 1); } } };
    walk(f.id, 1);
    if (!P.children(f.id, true).length) { body.append(d('pj-empty', `Henüz öğe yok. ${isRoot ? '+ Alt proje' : '+ Öğe'} ile ekle, ya da ✦ Planla ile bir planlayıcı ajana böldür.`)); }
    const addRow = d('tr dim add clk', d('ti', s('tw'), s('num'), s('tx', isRoot ? '+ Alt proje ya da öğe ekle…' : '+ Öğe ekle…')), s(''), s(''), s(''), s(''));
    // An item added here is a draft like the planner's: Planla draws only drafts.
    addRow.addEventListener('click', () => act('addChild', f, { draft: true }));
    body.append(addRow);
    cen.append(body);
    return [pnav(), cen, queueColumn()];
  }

  // ------------------------------------------------------------------ Pano (4-projeler)

  const COLUMNS = [
    ['todo', 'Planlandı', 'dot idle', (x) => x.status === 'todo'],
    ['run', 'Ajanda', 'dot run', (x) => x.status === 'running' || x.status === 'reopened'],
    ['rev', 'İncelemede', 'dot', (x) => x.status === 'done' || x.status === 'toReview'],
    ['ok', 'Bitti', 'dot', (x) => x.status === 'accepted'],
  ];
  function miniBar(it) {
    const e = s('mini');
    const kids = P.children(it.id);
    const parts = kids.length ? kids.map((k) => (k.status === 'accepted' ? 'd' : ['running', 'reopened'].includes(k.status) ? 'w' : '')) : (it.criteria || []).map((c) => (c.done ? 'd' : ''));
    if (!parts.length) { return null; }
    for (const c of parts.slice(0, 8)) { e.append(h('i', c ? { class: c } : null)); }
    return e;
  }
  /** The agent's last steps as small bars: done green, running ember, failed red (4: ÇALIŞIYOR cards). */
  function stepBar(live) {
    const steps = (live && live.steps) || [];
    if (!steps.length) { return null; }
    const e = s('mini steps');
    for (const x of steps) { e.append(h('i', { class: x === 'ok' ? 'd' : x === 'err' ? 'x' : 'w' })); }
    return e;
  }
  function boardCard(it, kind, pick) {
    const parent = it.parent && it.parent !== P.rootId ? P.byId.get(it.parent) : null;
    const card = d(`it clk${pick === it.id ? ' on' : ''}${kind === 'ok' ? ' done' : ''}`);
    if (parent && kind !== 'ok') { card.append(d('p', `${parent.title} ›`)); }
    card.append(d('t', it.title));
    const chat = lastChat(it);
    const live = liveOf(chat);
    if (kind === 'todo') {
      const f = d('f');
      if ((it.blocked || []).length) { f.append(pill(it, 'height:22px')); } else if (it.draft) { f.append(s('st draft', 'Taslak')); } else { f.append(miniBar(it) || s('chip', 'Henüz ajan yok')); }
      f.append(s('grow'));
      if (ready(it)) { f.append(btn('Başlat', 'sm', () => act('start', it))); }
      card.append(f);
    } else if (kind === 'run') {
      const f = d('f', chat ? av(chat, 'sm', true) : null, stepBar(live) || miniBar(it), s('grow'));
      const ask = live && live.ask ? 'İZİN' : it.needsYou ? 'SORU' : '';
      f.append(s(`tag ${ask ? 'wait' : 'run'}`, ask || (it.status === 'reopened' ? 'YENİDEN' : 'ÇALIŞIYOR')));
      card.append(f);
      const where = it.branch || (it.runtime && it.runtime.worktree);
      if (where) { card.append(s('chip', icon('branch'), tail(it.branch || '') || tail(where))); }
    } else if (kind === 'rev') {
      const f = d('f', chat ? av(chat, 'sm', true) : null);
      if (it.pr) { f.append(s('chip', icon('pr'), `${prNum(it.pr)}`)); }
      if (it.criteria && it.criteria.length) { f.append(s('faint', `${it.criteria.filter((c) => c.done).length}/${it.criteria.length} ölçüt`)); }
      card.append(f, d('f', s('grow'), btn('İncele', 'sm', (e) => { e.stopPropagation && e.stopPropagation(); openReview(it); })));
    } else {
      card.append(d('f', s('faint', `✓ kabul${it.pr ? ` · ${prNum(it.pr)}` : ''}`)));
    }
    card.addEventListener('click', () => ui({ item: it.id }));
    card.addEventListener('dblclick', () => act('open', it));
    return card;
  }
  function pano() {
    const f = focus();
    const board = h('section', 'panel board');
    const leafs = leaves(f.id);
    const doneN = leafs.filter((x) => x.status === 'accepted').length;
    const runN = leafs.filter((x) => ['running', 'reopened'].includes(x.status)).length;
    const revN = leafs.filter((x) => ['done', 'toReview'].includes(x.status)).length;
    const trees = new Set(leafs.map((x) => x.runtime && x.runtime.worktree).filter(Boolean)).size;
    const prs = leafs.filter((x) => x.pr).length;
    const rd = leafs.filter(ready);
    const pick = selected() || leafs.find((x) => ['running', 'reopened'].includes(x.status)) || f;
    const plus = btn('+ Öğe', 'sm primary', () => act('addChild', f));
    const all = btn('Hepsini ajanlara dağıt', 'sm', () => post({ op: 'startMany', project: P.id, items: rd.map((x) => ({ item: x.id })) }));
    all.disabled = !rd.length;
    const seg = d('seg2');
    const n = Math.max(1, leafs.length);
    seg.append(h('i', { style: `width:${(doneN / n) * 100}%;background:var(--ok)` }), h('i', { style: `width:${(runN / n) * 100}%;background:var(--ember)` }), h('i', { style: `width:${(revN / n) * 100}%;background:var(--a-violet)` }), h('i', { style: 'flex:1;background:var(--bg4)' }));
    board.append(d('bh', f.id === P.rootId ? d('crumb', `${P.title} ›`) : crumb(f), d('row', h('h1', { class: 'grow' }, f.id === P.rootId ? P.title : f.title), views('pano'), trees ? s('chip', `${trees} worktree`) : null, prs ? s('chip', `${prs} PR`) : null, plus, all), d('prog', seg, h('span', { class: 'muted', style: 'font-size:12px' }, `${doneN} / ${leafs.length} bitti · ${runN} ajanda · ${revN} incelemede`))));
    const cols = keepScroll(d('cols'), `board-${f.id}`);
    for (const [kind, label, dot, test] of COLUMNS) {
      const list = leafs.filter(test);
      const col = d('coll', d('ch', h('span', { class: dot, style: kind === 'rev' ? 'background:var(--a-violet)' : kind === 'ok' ? 'background:var(--ok)' : null }), label, s('n', list.length)));
      const shown = kind === 'ok' && list.length > 4 ? list.slice(0, 3) : list;
      for (const it of shown) { col.append(boardCard(it, kind, pick.id)); }
      if (shown.length < list.length) { col.append(d('it more', d('t faint', `+${list.length - shown.length} öğe daha`))); }
      if (kind === 'todo') { const a = h('button', { class: 'additem', type: 'button', onclick: () => act('addChild', f) }, '+ Öğe ekle'); col.append(a); }
      cols.append(col);
    }
    board.append(cols);
    return [plist(), board, detailColumn(pick)];
  }

  const COLUMN_TAG = { todo: ['idle', 'PLANLANDI'], running: ['run', 'AJANDA'], reopened: ['run', 'AJANDA'], done: ['wait', 'İNCELEMEDE'], toReview: ['wait', 'İNCELEMEDE'], accepted: ['run', 'BİTTİ'], dropped: ['idle', 'BIRAKILDI'] };
  /** A parent's tag, from where its items are (its own status stays "todo" while they move). */
  function groupTag(pr) {
    const bar = pr.bar || {};
    if (bar.running) { return COLUMN_TAG.running; }
    if (bar.review) { return COLUMN_TAG.toReview; }
    if (pr.leaves && bar.accepted >= pr.leaves) { return COLUMN_TAG.accepted; }
    if (bar.accepted) { return ['run', 'SÜRÜYOR']; }
    return COLUMN_TAG.todo;
  }
  function detailColumn(it) {
    const col = h('aside', 'panel det');
    const kids = P.children(it.id);
    const pr = it.progress || { done: 0, total: 0 };
    const [tone, word] = kids.length ? groupTag(pr) : COLUMN_TAG[it.status] || COLUMN_TAG.todo;
    const path0 = [P.title, ...P.ancestors(it.id).filter((x) => x.id !== P.rootId).map((x) => x.title)].join(' › ');
    const hd = d('hd', d('row', h('span', { class: 'faint', style: 'font-size:12px' }, it.id === P.rootId ? P.title : path0), s('grow'), s(`tag ${tone}`, word)), h('h2', null, it.id === P.rootId ? P.title : it.title));
    if (kids.length) { const bar = d('bar grow', h('i', { style: `width:${pr.total ? (pr.done / pr.total) * 100 : 0}%;background:var(--ok)` })); hd.append(d('prog', bar, h('span', { class: 'muted', style: 'font-size:12px' }, `${pr.done} / ${pr.total}`))); }
    col.append(hd);
    const bd = keepScroll(d('bd'), `det-${it.id}`);
    if (kids.length) {
      const sec = d(null, h('div', { class: 'h-label', style: 'margin-bottom:6px' }, 'Alt öğeler'));
      for (const k of kids.slice(0, 12)) {
        const box = s(`box${k.status === 'accepted' ? ' d' : ['running', 'reopened'].includes(k.status) ? ' w' : ''}`, k.status === 'accepted' ? '✓' : '');
        const row = d('chk clk', box, s(k.status === 'todo' && (k.blocked || []).length ? 'muted' : null, k.title), s('grow'), ['running', 'reopened'].includes(k.status) ? s('dot run') : k.needsYou ? s('dot wait') : null);
        row.addEventListener('click', () => ui({ item: k.id }));
        sec.append(row);
      }
      bd.append(sec);
    } else if (it.criteria && it.criteria.length) {
      const sec = d(null, h('div', { class: 'h-label', style: 'margin-bottom:6px' }, 'Kabul ölçütleri'));
      for (const c of it.criteria) { sec.append(d('chk', s(`box${c.done ? ' d' : ''}`, c.done ? '✓' : ''), s(null, c.text))); }
      bd.append(sec);
    }
    const chat = lastChat(it);
    if (chat) {
      const live = liveOf(chat);
      const acc = accountOf(chat.account);
      const card = d('agentcard', d('row', av(chat, 'sm', true), d('grow', h('div', { style: 'font-weight:600;font-size:12.5px' }, chat.nickname || 'Ajan'), h('div', { class: 'faint', style: 'font-size:11.5px' }, [live && live.model, acc ? acc.label : chat.account].filter(Boolean).join(' · '))), btn('Sohbeti aç', 'sm', () => post({ op: 'openChat', project: P.id, item: it.id, role: 'worker' }))));
      // What the agent is doing now, in words: "Düzenliyor DayPlanScreen.tsx"; idle, its last step.
      const NOW = { edit: 'Düzenliyor', read: 'Okuyor', execute: 'Çalıştırıyor', search: 'Arıyor', fetch: 'İndiriyor', delete: 'Siliyor', move: 'Taşıyor' };
      const short = (t) => String(t || '').replace(/^(Read|Grep|Search|Find|Glob|List|Edit|Write|Run|Fetch|Bash)\s+/i, '').split('/').pop();
      const lastStep = live && live.last && VERBS[live.last.kind] ? `son: ${VERBS[live.last.kind].toLowerCase()} ${short(live.last.what)}` : '';
      const state = live ? (live.ask ? ['wait', 'İzin istiyor', live.ask.title] : live.live ? ['run', NOW[live.live.kind] || 'Çalışıyor', NOW[live.live.kind] ? short(live.live.what) : live.live.what] : live.state === 'running' ? ['run', 'Düşünüyor', ''] : ['idle', 'Mesajını bekliyor', lastStep]) : ['idle', closedChat(chat) ? 'İş bitince sohbet kapandı' : chat.ended ? 'Sohbet bitti' : 'Sohbet kapalı', ''];
      card.append(d('lv', s(`dot ${state[0]}`), state[1], state[2] ? h('span', { class: 'mono ell', style: 'color:var(--tx)' }, state[2]) : null));
      bd.append(card);
    }
    const kv = d('kv');
    const rt = it.runtime || {};
    if (rt.worktree) { kv.append(s(null, 'Worktree'), s('mono', rt.worktree.replace(P.folder, '.'))); }
    if (it.branch) { kv.append(s(null, 'Dal'), s('mono', `${it.branch}${rt.base ? ` ← ${rt.base}` : ''}`)); }
    if (it.pr) { kv.append(s(null, 'PR'), s(null, prNum(it.pr))); }
    const ch = D.change && D.change.item === it.id ? D.change : null;
    if (ch) { kv.append(s(null, 'Değişiklik'), ch.files ? s(null, s('plus', `+${ch.add.toLocaleString('tr-TR')}`), ' ', s('minus', `−${ch.del.toLocaleString('tr-TR')}`), ` · ${ch.files} dosya`) : s('faint', 'henüz yok')); }
    const deps = (it.blockedBy || []).map((id) => P.byId.get(id)).filter(Boolean);
    if (deps.length) { kv.append(s(null, 'Bağımlı'), s(null, deps.map((x) => `${numText(x)} ${x.title}${(it.blocked || []).includes(x.id) ? ' (bekleniyor)' : ''}`).join(', '))); }
    if (it.result) { kv.append(s(null, 'Sonuç'), s(null, it.result)); }
    if (kv.childNodes.length) { bd.append(kv); }
    if (!kids.length && !chat && it.description) { bd.append(h('div', { class: 'muted', style: 'font-size:12.5px;line-height:1.5;white-space:pre-wrap' }, it.description)); }
    const lines = D.log && D.log.item === it.id ? D.log.lines : null;
    if (lines && lines.length) {
      const sec = d(null, h('div', { class: 'h-label', style: 'margin-bottom:8px' }, 'Son olanlar'));
      for (const l of lines.slice(-6).reverse()) { sec.append(d('chk', h('span', { class: 'faint mono tm' }, l.at ? hhmm(l.at) : ''), s(null, logLine(l)))); }
      bd.append(sec);
    }
    col.append(bd);
    // While the agent works: look at its diff, have it run the tests, open (or have it open) the PR.
    // Otherwise: its chat, and the next step (start, continue, or the review).
    const ft = d('ft');
    const tell = (what) => post({ op: 'tell', project: P.id, item: it.id, what });
    const openChat = () => post({ op: 'openChat', project: P.id, item: it.id, role: 'worker' });
    if (['running', 'reopened'].includes(it.status) && chat) {
      ft.append(btn('Farkı incele', '', () => openReview(it)), btn('Testleri çalıştır', '', (e) => { e.disabled = true; tell('tests'); }), s('grow'));
      ft.append(it.pr ? btn('PR aç', 'primary', () => post({ op: 'openPr', project: P.id, item: it.id })) : btn('PR aç', 'primary', (e) => { e.disabled = true; tell('pr'); }, 'Ajan dalı gönderip PR açar'));
    } else if (['done', 'toReview'].includes(it.status)) {
      ft.append(btn('İncele', '', () => openReview(it)));
      if (chat) { ft.append(btn('Sohbeti aç', 'ghost', openChat)); }
      ft.append(s('grow'), btn('Kabul et', 'primary', () => act('accept', it)));
    } else {
      if (chat) { ft.append(btn('Sohbeti aç', '', openChat)); }
      ft.append(s('grow'));
      if (ready(it)) { ft.append(btn('Başlat', 'primary', () => act('start', it))); } else if (chat && it.status !== 'accepted') { ft.append(btn('Devam et', 'primary', () => act('continue', it))); }
    }
    col.append(ft);
    return col;
  }
  const LOG_WORDS = { created: 'Oluşturuldu', status: 'Durum', chat: 'Sohbet açıldı', question: 'Soru', answer: 'Cevaplandı', plan: 'Planlayıcı başladı', 'plan accepted': 'Plan onaylandı', 'plan discarded': 'Plan atıldı', 'review started': 'İnceleme başladı', review: 'İnceleme', claims: 'Ölçütler işaretlendi', attach: 'Sonuç eklendi', flags: 'İşaretler', edit: 'Düzenlendi', move: 'Taşındı', refused: 'Reddedildi', proposal: 'Öneri', 'chat closed': 'Sohbet kapandı' };
  const STATUS_WORDS = { todo: 'yapılacak', running: 'çalışıyor', done: 'bitti', toReview: 'incelemede', accepted: 'kabul', reopened: 'yeniden açıldı', dropped: 'bırakıldı' };
  function logLine(l) {
    const who = /^agent /.test(l.by) ? l.by.slice(6) : l.by === 'user' ? 'Sen' : l.by;
    let what = LOG_WORDS[l.kind] || l.kind;
    if (l.kind === 'status' && /→/.test(l.text)) { const [a, c] = l.text.split('→'); what = `${STATUS_WORDS[a] || a || '…'} → ${STATUS_WORDS[c] || c}`; }
    else if (l.text) { what = `${what}: ${l.text}`; }
    return `${who ? `${who} · ` : ''}${what}`;
  }

  // ------------------------------------------------------------------ Harita (4b)

  function harita() {
    const f = focus();
    const cen = h('section', 'panel cen');
    const ph = d('ph sub');
    ph.append(f.id === P.rootId ? d('crumb', `${P.title} ›`) : crumb(f, false));
    ph.append(d('row', h('h1', { class: 'grow' }, f.id === P.rootId ? P.title : f.title), headTools('harita', '+ Öğe')));
    if (f.description) { ph.append(d('goal', f.description.split('\n').filter((l) => l.trim()).slice(0, 2).join(' '))); } else { ph.append(h('div', { style: 'height:8px' })); }
    const chips = d('row');
    if (f.branch || f.id === P.rootId) { chips.append(s('chip', icon('branch'), b(f.branch || P.baseBranch), f.runtime && f.runtime.base ? ` ← ${f.runtime.base}` : f.id === P.rootId ? '' : ` ← ${P.baseBranch}`)); }
    if (P.branching === 'nested' && P.children(f.id).length) { chips.append(s('chip', 'Alt öğeler bu daldan açılır')); }
    if (f.pr) { chips.append(s('chip', icon('pr'), b(prNum(f.pr)))); }
    if (f.criteria && f.criteria.length) { chips.append(s('chip', 'Ölçütler ', b(`${f.criteria.filter((c) => c.done).length}/${f.criteria.length}`))); }
    if (chips.childNodes.length) { ph.append(chips); }
    const all = leaves(f.id);
    const rdN = all.filter(ready).length;
    const lockN = all.filter((x) => x.status === 'todo' && (x.blocked || []).length).length;
    ph.append(ruBar(f, 'margin-top:12px'), legend(f, null, `${rdN} hazır · ${lockN} kilitli`));
    cen.append(ph);
    cen.append(mapCanvas(f));
    return [pnav(), cen, mapColumn(f)];
  }

  function mapCanvas(f) {
    const canvas = keepScroll(d('canvas'), `map-${f.id}`);
    const lanesOf = P.children(f.id);
    if (!lanesOf.length) { canvas.append(d('pj-empty', 'Bu öğenin altında öğe yok. + Öğe ile ekle ya da ✦ Planla ile böldür.')); return canvas; }
    const lanes = lanesOf.map((ln) => ({ ln, nodes: isLeaf(ln) ? [ln] : leaves(ln.id) }));
    const inMap = new Map();
    for (const l of lanes) { for (const n of l.nodes) { inMap.set(n.id, l); } }
    // A node's column: one after the deepest of the nodes it waits for, on this map.
    const level = new Map();
    const lv = (n, seen = new Set()) => {
      if (level.has(n.id)) { return level.get(n.id); }
      if (seen.has(n.id)) { return 0; }
      seen.add(n.id);
      const deps = (n.blockedBy || []).map((id) => P.byId.get(id)).filter((x) => x && inMap.has(x.id));
      // A dependency on a parent on the map counts as its leaves.
      const v = deps.length ? 1 + Math.max(...deps.map((x) => lv(x, seen))) : 0;
      level.set(n.id, v);
      return v;
    };
    for (const l of lanes) { for (const n of l.nodes) { lv(n); } }
    const NODE_W = 136, NODE_H = 70, COL = 160, X0 = 106, ROW = 86, PAD = 40;
    const pos = new Map();
    let y = 0;
    const laneEls = [];
    for (const l of lanes) {
      const rows = new Map();
      for (const n of l.nodes) { const c = level.get(n.id) || 0; const r = rows.get(c) || 0; rows.set(c, r + 1); pos.set(n.id, { x: X0 + c * COL, y: y + PAD + r * ROW }); }
      const height = Math.max(150, PAD * 2 + (Math.max(1, ...rows.values()) - 1) * ROW + NODE_H - 10);
      laneEls.push({ l, top: y, height });
      y += height;
    }
    const width = X0 + (Math.max(0, ...level.values()) + 1) * COL + 40;
    const inner = d('inner');
    inner.style.cssText = `height:${y + 44}px;min-width:${width}px`;
    for (const { l, top, height } of laneEls) {
      const pr = l.ln.progress || { done: 0, total: 0 };
      const lane = d('lane', d('lb', b(l.ln.title), s(null, `${numText(l.ln)} · ${pr.total ? `${pr.done}/${pr.total}` : statusOf(l.ln)[1]}`), ruBar(l.ln)));
      lane.style.cssText = `top:${top}px;height:${height}px`;
      lane.firstChild.classList.add('clk');
      lane.firstChild.addEventListener('click', () => ui({ node: l.ln.id, item: '' }));
      inner.append(lane);
    }
    const edges = svg('svg', { class: 'edges', width, height: y });
    const dots = [];
    for (const l of lanes) {
      for (const n of l.nodes) {
        const to = pos.get(n.id);
        for (const id of n.blockedBy || []) {
          const from = pos.get(id);
          const dep = P.byId.get(id);
          if (!from || !dep) { continue; }
          const x1 = from.x + NODE_W, y1 = from.y + 35, x2 = to.x, y2 = to.y + 35;
          const mid = (x1 + x2) / 2;
          const cls = ['accepted', 'dropped'].includes(dep.status) || (P.depsNeed === 'done' && ['done', 'toReview'].includes(dep.status)) ? 'e-ok' : ['done', 'toReview'].includes(dep.status) ? 'e-rev' : 'e-wait';
          edges.append(svg('path', { class: cls, d: `M${x1} ${y1} C${mid} ${y1} ${mid} ${y2} ${x2} ${y2}` }));
          if (cls === 'e-ok') { dots.push([x2, y2]); }
        }
      }
    }
    for (const [cx, cy] of dots) { edges.append(svg('circle', { cx, cy, r: 3 })); }
    inner.append(edges);
    for (const l of lanes) { for (const n of l.nodes) { inner.append(mapNode(n, pos.get(n.id))); } }
    canvas.append(inner);
    const lg = d('maplegend', h('span', { style: 'color:var(--ok)' }, '━ karşılandı'), h('span', { style: 'color:var(--a-violet)' }, '━ bitti, incelemede'), s(null, '┅ bekliyor'), s(null, `Kilitli öğe, bağlı olduğu öğeler ${P.depsNeed === 'done' ? 'bitince' : 'kabul edilince'} açılır.`));
    canvas.append(lg);
    return canvas;
  }
  function mapNode(n, p) {
    const [cls] = statusOf(n);
    const kind = n.needsYou ? 'you' : cls === 'ok' ? 'ok' : cls === 'rev' ? 'rev' : cls === 'run' ? 'run' : ready(n) ? 'rdy' : cls === 'lock' ? 'lock' : '';
    const e = d(`nd clk ${kind}${D.sel.item === n.id ? ' on' : ''}`);
    e.style.cssText = `left:${p.x}px;top:${p.y}px`;
    const a = d('a');
    if (kind === 'lock') { a.append(icon('lock')); }
    a.append(numText(n));
    const chat = lastChat(n);
    if (chat && kind !== 'lock') { a.append(av(chat, 'xxs')); }
    if (kind === 'rdy') { a.append(s('tag ember', 'HAZIR')); }
    e.append(a, d('t', n.title));
    if (kind === 'ok') { e.append(s('s st ok', h('i'), '✓')); }
    else if (kind === 'you') { e.append(s('s st you', h('i'), n.runtime && n.runtime.question ? 'Soru' : 'İzin')); }
    else if (kind === 'rev') { e.append(s('s st rev', h('i'), n.pr ? prNum(n.pr) : 'İnceleme')); }
    e.title = `${numText(n)} ${n.title} · ${statusOf(n)[1]}`;
    e.addEventListener('click', () => ui({ item: D.sel.item === n.id ? '' : n.id }));
    e.addEventListener('dblclick', () => act('open', n));
    return e;
  }
  function accountPick(it) {
    // The emptiest account by default; one with a zero balance after those with credit (it stays on the list).
    const chosen = picked.get(it.id) || (it.runtime && it.runtime.account) || (D.accounts.slice().sort((a, c) => Number(!!a.noCredit) - Number(!!c.noCredit) || (a.used || 0) - (c.used || 0))[0] || {}).id || '';
    if (chosen && !picked.has(it.id)) { picked.set(it.id, chosen); }
    const acc = accountOf(chosen);
    const wrap = d('acc2');
    if (acc) { wrap.append(logo(acc.tool)); }
    const sel = h('select', { title: 'Hesap' });
    for (const a of D.accounts) { const o = h('option', { value: a.id }, `${a.toolName} · ${a.label}`); if (a.id === chosen) { o.selected = true; } sel.append(o); }
    sel.addEventListener('change', () => { picked.set(it.id, sel.value); draw(); });
    sel.addEventListener('click', (e) => e.stopPropagation());
    wrap.append(sel);
    if (acc) { wrap.append(s('faint', acc.used >= 100 ? '· dolu' : acc.noCredit ? `· ${acc.balance || 'bakiye 0 · ücretsiz modeller kullanılabilir'}` : acc.used ? `· %${acc.used}` : '· boşta')); }
    return wrap;
  }
  function mapColumn(f) {
    const col = keepScroll(h('aside', 'panel rp2'), `mapcol-${f.id}`);
    col.style.overflow = 'auto';
    const rd = P.under(f.id).filter(ready);
    const blk = d('blk', d('hd', s('ember', '▶'), h('b', { class: 'grow', style: 'font-weight:600' }, 'Başlamaya hazır'), s('faint', `${rd.length} öğe`)));
    if (!rd.length) { blk.append(h('div', { class: 'faint', style: 'font-size:12px' }, 'Başlamaya hazır öğe yok: hepsi başladı ya da bir şeyi bekliyor.')); }
    for (const it of rd) {
      const on = !unchecked.has(it.id);
      const cb = h('button', { class: `cb${on ? '' : ' off'}`, type: 'button', onclick: () => { if (on) { unchecked.add(it.id); } else { unchecked.delete(it.id); } draw(); } }, on ? '✓' : '');
      blk.append(d('ready', cb, d('grow', d(null, s('num', numText(it)), ` ${it.title}`), accountPick(it))));
    }
    const chosen = rd.filter((x) => !unchecked.has(x.id));
    if (rd.length) {
      const go = btn(`${chosen.length} öğeyi başlat · her biri kendi worktree'sinde`, 'primary', () => post({ op: 'startMany', project: P.id, items: chosen.map((x) => ({ item: x.id, account: picked.get(x.id) || '' })) }));
      go.style.cssText = 'width:100%;justify-content:center;margin-top:14px;height:32px';
      go.disabled = !chosen.length;
      blk.append(go);
    }
    col.append(blk);
    if (f.criteria && f.criteria.length) {
      const c = d('blk', d('hd', h('b', { class: 'grow', style: 'font-weight:600' }, f.id === P.rootId ? 'Projenin kabul ölçütleri' : 'Alt projenin kabul ölçütleri'), s('faint', `${f.criteria.filter((x) => x.done).length}/${f.criteria.length}`)));
      for (const k of f.criteria) { c.append(d('chk', s(`box${k.done ? ' d' : ''}`, k.done ? '✓' : ''), s(null, k.text))); }
      col.append(c);
    }
    const chats = [f, ...P.under(f.id)].flatMap((x) => ((x.runtime && x.runtime.chats) || []).filter((c) => !c.ended || liveOf(c)).map((c) => ({ c, x })));
    const seen = new Set();
    const people = chats.reverse().filter(({ c }) => { if (seen.has(c.sessionId)) { return false; } seen.add(c.sessionId); return true; });
    const ag = d('blk', d('hd', h('b', { class: 'grow', style: 'font-weight:600' }, f.id === P.rootId ? 'Bu projede' : 'Bu alt projede'), s('faint', `${people.length} ajan`)));
    ag.style.borderBottom = '0';
    if (!people.length) { ag.append(h('div', { class: 'faint', style: 'font-size:12px' }, 'Henüz çalışan ajan yok.')); }
    for (const { c, x } of people) {
      const live = liveOf(c);
      const acc = accountOf(c.account);
      const st = live ? (live.ask ? ['you', 'İzin'] : ['running', 'starting'].includes(live.state) ? ['run', 'Çalışıyor'] : ['todo', 'Boşta']) : ['todo', c.ended ? 'Bitti' : 'Kapalı'];
      ag.append(d('agr', av(c, 'sm', true), s('grow', c.nickname || 'Ajan', s('faint', ` · ${c.role === 'reviewer' ? 'inceleyen' : c.role === 'planner' ? 'planlayıcı' : numText(x)}${acc && acc.tool !== 'claude' ? '' : ''}`)), h('span', { class: `st ${st[0]}`, style: 'height:20px' }, h('i'), st[1])));
    }
    col.append(ag);
    return col;
  }

  // ------------------------------------------------------------------ Planla (4c)

  function plannerColumn(it, wide) {
    const pl = D.planner;
    const col = h('section', 'panel chat');
    const acc = pl && accountOf(pl.account);
    const fakeChat = pl ? { nickname: pl.nickname, account: pl.account, sessionId: pl.sessionId } : null;
    const live = pl && D.chats[pl.sessionId];
    const head = d('chead', fakeChat ? av(fakeChat, 'sm', true) : null, d('grow', h('div', { style: 'font-weight:600;font-size:13px' }, pl ? `${pl.nickname || 'Planlayıcı'} · planlayıcı` : 'Planlayıcı'), h('div', { class: 'faint', style: 'font-size:11.5px' }, pl ? [live && live.model, acc ? acc.label : pl.account, 'yalnız taslağı değiştirebilir'].filter(Boolean).join(' · ') : 'Henüz bir planlayıcı ajan yok')));
    if (wide) { head.append(s('chip', 'Proje: ', b(P.title)), s('chip', s('ember', '✦'), 'Faustian MCP')); } else { head.append(s('chip', `${P.title}${it.id === P.rootId ? '' : ' › '}`, it.id === P.rootId ? null : b(numText(it)))); }
    col.append(head);
    const tl = keepScroll(d(wide ? 'tl2' : 'tl'), `plan-${it.id}-${wide ? 'w' : 'n'}`);
    if (!pl) {
      tl.append(d('pj-empty', 'Bir planlayıcı ajan bu öğeyi alt öğelere böler; taslak sağda görünür, sen onaylayınca projeye yazılır.'), d('row', btn('✦ Planlayıcı başlat', 'primary', () => act('breakDown', it))));
    } else if (!pl.open) {
      tl.append(d('pj-empty', 'Planlayıcının sohbeti kapalı. Açınca konuşmaya buradan devam edebilirsin.'), d('row', btn('Sohbeti aç', '', () => post({ op: 'openChat', project: P.id, item: it.id, role: 'planner' }))));
    } else {
      let steps = [];
      const flush = (into) => { if (!steps.length) { return; } const e = d('steps'); for (const c of stepChips(steps).slice(-4)) { e.append(c); } into.append(e); steps = []; };
      pl.messages.forEach((m, n) => {
        if (m.kind === 'tool') { steps.push(m); return; }
        if (m.kind === 'user') {
          if (wide) { tl.append(d('msg mine', d('av xs', 'SN'), d(null, d('who3', 'Sen', s(null, m.time ? hhmm(m.time) : '')), d('body', m.text)))); }
          else { tl.append(d('me', m.text)); }
          return;
        }
        const bodyBox = d(null);
        if (wide) { bodyBox.append(d('who3', pl.nickname || 'Planlayıcı', s(null, m.time ? hhmm(m.time) : ''))); }
        if (steps.length && wide) { const tc = d('tcalls'); for (const t of steps.slice(-6)) { tc.append(d('tc', s(t.status === 'failed' ? 'errk' : 'okk', t.status === 'completed' ? '✓' : t.status === 'failed' ? '✕' : '·'), s('nm2', t.title || 'Araç'), t.out ? s('res', `→ ${t.out}`) : s('res'))); } bodyBox.append(tc); steps = []; } else { flush(bodyBox); }
        if (m.text) { bodyBox.append(d('body', m.text)); }
        if (m.choices) { bodyBox.append(choiceCard(it, m, n)); }
        if (m.items) { bodyBox.append(h('div', { class: 'body faint', style: 'margin-top:6px;font-size:12px' }, 'Taslak öğeler sağda. Onaylarsan projeye yazılır.')); }
        if (wide && staffTableFor) { /* the staff card follows the last reply */ }
        const avEl = av(fakeChat, 'sm');
        tl.append(d(wide ? 'msg' : 'ag2', avEl, bodyBox));
      });
      if (steps.length) { const bx = d(null); flush(bx); tl.append(d(wide ? 'msg' : 'ag2', av(fakeChat, 'sm'), bx)); }
      if (live && live.ask) { tl.append(d('q you', d('d', `İzin istiyor: ${live.ask.title}`), d('row', btn('İzin ver', 'sm primary', () => post({ op: 'decide', project: P.id, item: it.id, kind: 'allow_once' })), btn('Sohbet →', 'sm ghost', () => post({ op: 'openChat', project: P.id, item: it.id, role: 'planner' }))))); }
      if (wide) { tl.append(staffCard()); }
    }
    const key = `plan-${it.id}`;
    const ta = field('textarea', key, { rows: 2, placeholder: wide ? `${(pl && pl.nickname) || 'Planlayıcı'}'ya yaz… ör. "listeyi yalnız ${numText(P.children(P.rootId)[0] || {}) || '1'} için göster"` : 'Planlayıcıya yaz… (taslağı birlikte düzenliyorsunuz)' });
    const sendNow = () => { const v = (texts.get(key) || '').trim(); if (!v || !pl) { return; } texts.delete(key); post({ op: 'send', project: P.id, item: it.id, text: v }); draw(); };
    ta.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); sendNow(); } });
    const send = h('button', { class: 'send', type: 'button', title: 'Gönder', onclick: sendNow }, '↑');
    send.disabled = !pl;
    const bar = d(wide ? 'cbar' : 'b', s('grow'), send);
    if (live && live.model) { bar.insertBefore(s('chip', b(live.model)), bar.firstChild); }
    col.append(tl, d(wide ? 'composer' : 'comp', ta, bar));
    return col;
  }
  let staffTableFor = null;

  /** Tool steps as short chips in words: "Okudu modules/payments +12", one per run of the same kind. */
  const VERBS = { read: 'Okudu', search: 'Aradı', edit: 'Düzenledi', delete: 'Sildi', move: 'Taşıdı', execute: 'Çalıştırdı', fetch: 'İndirdi', think: 'Düşündü' };
  function stepChips(steps) {
    const groups = [];
    for (const t of steps) {
      const last = groups[groups.length - 1];
      if (last && last.kind === t.toolKind && VERBS[t.toolKind]) { last.n++; continue; }
      groups.push({ kind: t.toolKind, title: t.title || '', n: 1, failed: t.status === 'failed' });
    }
    return groups.map((g) => {
      const what = g.title.replace(/^(Read|Grep|Search|Find|Glob|List|Edit|Write|Run|Fetch|Bash)\s+/i, '').replace(/^.*\/([^/]+\/[^/]+)$/, '$1');
      const e = s(`step${g.failed ? ' fail' : ''}`);
      if (VERBS[g.kind]) { e.append(VERBS[g.kind], ' ', h('span', { class: 'mono' }, what)); } else { e.append(what || 'Araç'); }
      if (g.n > 1) { e.append(s('faint', `+${g.n - 1}`)); }
      e.title = g.title;
      return e;
    });
  }
  /** The planner's questions with options (4c): pick one per question, then send the answers. */
  const picks = new Map();
  function choiceCard(it, m, n) {
    // Keyed by the message itself (its time and questions), not its place: the list is a sliding window.
    const key = `${it.id}:${m.time || n}:${m.choices.map((c) => c.q).join('|')}`;
    const got = picks.get(key) || {};
    const card = d('choice');
    m.choices.forEach((c, qi) => {
      card.append(d('cq', `${qi + 1}. ${c.q}`));
      const row = d('copts');
      for (const o of c.options) {
        const b2 = h('button', { class: `copt${got[qi] === o ? ' on' : ''}`, type: 'button' }, o);
        b2.addEventListener('click', () => { picks.set(key, { ...got, [qi]: o }); draw(); });
        row.append(b2);
      }
      card.append(row);
    });
    const done = m.choices.every((c, qi) => got[qi]);
    const send = btn('Cevapla', 'sm primary', () => { post({ op: 'send', project: P.id, item: it.id, text: m.choices.map((c, qi) => `${qi + 1}. ${c.q} ${got[qi]}`).join('\n') }); picks.set(key, { ...got, sent: true }); draw(); });
    send.disabled = !done || got.sent;
    card.append(d('row', s('grow'), got.sent ? s('faint', 'Cevaplandı') : send));
    return card;
  }

  /** DEĞİŞTİ, TAŞINDI, YENİ or +N ÖLÇÜT: what the planner's last turn did to this draft (by its title). */
  function planMark(c) {
    const m = D.plan && D.plan.marks[c.title.trim().toLowerCase()];
    if (!m) { return null; }
    const [cls, word] = m === 'new' ? ['nw', 'YENİ'] : m === 'moved' ? ['mv', 'TAŞINDI'] : m === 'changed' ? ['ch', 'DEĞİŞTİ'] : ['ad', `${m} ÖLÇÜT`];
    return s(`pmark ${cls}`, word);
  }
  /** BOYUT: the size the planner gave (S, M, L) as one to three bars. */
  function sizeCell(c, parent) {
    if (parent || !c.size) { return s('sz faint', parent ? '' : '—'); }
    const n = { S: 1, M: 2, L: 3 }[c.size];
    const e = s('sz');
    e.title = { S: 'Küçük', M: 'Orta', L: 'Büyük' }[c.size];
    for (let i = 0; i < 3; i++) { e.append(h('i', i < n ? { class: 'on' } : null)); }
    return e;
  }
  /** The criteria editor under a draft row (4c): tick criteria, split, merge into the one above, ask the planner. */
  function critEditor(c) {
    const sibs = P.children(c.parent || P.rootId);
    const above = sibs[sibs.findIndex((x) => x.id === c.id) - 1];
    const tools = d('row', s('h-label grow', 'Kabul ölçütleri'), btn('Böl', 'sm ghost', () => act('breakDown', c)));
    if (above && above.draft) { tools.append(btn('Üstüne birleştir', 'sm ghost', (e) => { e.disabled = true; post({ op: 'mergeUp', project: P.id, item: c.id }); }, `${numText(above)} ${above.title} ile birleşir`)); }
    const ask = btn('', 'sm', () => { texts.set(`plan-${focus().id}`, `${numText(c)} ${c.title}: `); draw(); const ta = document.querySelector(`[data-keep="plan-${focus().id}"]`); if (ta) { ta.focus(); } });
    ask.append(s('ember', '✦ '), 'Planlayıcıya sor');
    tools.append(ask);
    const exp = d('exp', tools);
    tools.style.marginBottom = '6px';
    if (c.description) { exp.append(d('desc', c.description)); }
    (c.criteria || []).forEach((k, index) => {
      const row = d(`crit2 clk${k.done ? ' done' : ''}`, s(`box${k.done ? ' d' : ''}`, k.done ? '✓' : ''), s(null, k.text));
      row.addEventListener('click', () => post({ op: 'crit', project: P.id, item: c.id, index }));
      exp.append(row);
    });
    // What the planner took out in its last turn, struck through.
    for (const t of (D.plan && D.plan.dropped[c.title.trim().toLowerCase()]) || []) { exp.append(d('crit2 gone', s('box'), s(null, t))); }
    if (!(c.criteria || []).length && !c.description) { exp.append(h('div', { class: 'faint', style: 'font-size:12px' }, 'Ölçüt yok. Planlayıcıya sorabilirsin.')); }
    return exp;
  }
  let comparePlan = false;
  function draftRows(it, body, depth) {
    for (const c of P.children(it.id)) {
      if (!c.draft) { continue; }
      const kids = P.children(c.id).filter((x) => x.draft);
      const open = toggled.has(`d-${c.id}`) ? toggled.get(`d-${c.id}`) : kids.length > 0 && depth < 2;
      const row = d(`dr clk${kids.length ? ' par' : ''}${D.sel.item === c.id ? ' hl' : ''}`);
      const ti = d('ti', icon('grip', 'grip'));
      for (let n = 1; n < depth; n++) { ti.append(s('gd')); }
      const tw = s('tw', kids.length || (c.criteria || []).length || c.description ? (open || D.sel.item === c.id ? '▾' : '▸') : '');
      ti.append(tw, s('num', numText(c)), s('tx', c.title), modeChip(modeOf(c)));
      const mark = planMark(c);
      if (mark) { ti.append(mark); }
      const deps = (c.blockedBy || []).map((id) => P.byId.get(id)).filter(Boolean);
      row.append(ti, s('m', kids.length ? `${kids.length} öğe` : `${(c.criteria || []).length} ölçüt`), sizeCell(c, kids.length), s('dep', deps.length ? `← ${deps.map((x) => numText(x)).join(', ')}` : '—'), !kids.length && !deps.length ? h('span', { class: 'tag ember', style: 'justify-self:start' }, 'HAZIR') : s(''));
      row.addEventListener('click', () => { if (kids.length) { toggled.set(`d-${c.id}`, !open); } ui({ item: D.sel.item === c.id ? '' : c.id }); });
      body.append(row);
      if (D.sel.item === c.id && !kids.length) { body.append(critEditor(c)); }
      if (kids.length && open) { draftRows(c, body, depth + 1); }
    }
  }
  function planla() {
    const f = focus();
    const drafts = P.under(f.id).filter((x) => x.draft);
    const draftAll = P.items.filter((x) => x.draft && P.ancestors(x.id).some((a) => a.id === f.id));
    const list = draftAll.length ? draftAll : drafts;
    const panel = h('section', 'panel draft');
    const heads = P.children(f.id).filter((x) => x.draft);
    const crit = list.reduce((n, x) => n + (x.criteria || []).length, 0);
    const firstReady = P.under(f.id).filter((x) => x.draft).find((x) => !P.children(x.id).some((k) => k.draft) && !(x.blockedBy || []).length);
    const pv = D.plan || { versions: 0 };
    const top = d('row', h('span', { class: 'faint', style: 'font-size:12px' }, f.id === P.rootId ? `${P.title} ›` : `${P.title} › ${numText(f)}`), h('span', { class: 'st draft', style: 'margin-left:6px' }, list.length ? `Taslak${pv.versions ? ` · ${pv.versions}. sürüm` : ''}` : 'Taslak yok'), s('grow'));
    if (pv.canUndo) {
      top.append(h('a', { class: 'plink', title: 'Taslak bir önceki sürümüne döner', onclick: () => post({ op: 'undoPlan', project: P.id, item: f.id }) }, 'Geri al ', h('span', { class: 'kbd' }, '⌘Z')), s('faint', ' · '), h('a', { class: `plink${comparePlan ? ' on' : ''}`, onclick: () => { comparePlan = !comparePlan; draw(); } }, comparePlan ? 'karşılaştırmayı kapat' : 'önceki sürümle karşılaştır'));
    }
    top.append(views('agac'));
    top.lastChild.querySelector('a.on').classList.remove('on');
    const dh = d('dh', top, d('row', h('h1', { class: 'grow' }, f.id === P.rootId ? P.title : f.title)));
    dh.children[1].style.marginTop = '4px';
    if (f.description) { dh.append(d('goal', f.description.split('\n').filter((l) => l.trim()).slice(0, 2).join(' '))); } else { dh.append(h('div', { style: 'height:8px' })); }
    // The heads' mode among the drafts only: in order when one waits for another, else together.
    const headIds = new Set(heads.map((x) => x.id));
    const m = heads.some((x) => (x.blockedBy || []).some((id) => headIds.has(id))) ? 'seq' : heads.length > 1 ? 'par' : null;
    dh.append(d('row', s('chip', icon('branch'), b(f.branch || P.baseBranch), f.branch ? ` ← ${(f.runtime && f.runtime.base) || P.baseBranch}` : ''), s('chip', b(list.length), ` öğe · ${heads.length} başlık`), m ? s('chip', 'Başlıklar ', modeChip(m)) : null, list.length ? s('chip', b(list.filter((x) => !(x.blockedBy || []).length && !P.children(x.id).some((k) => k.draft)).length), ' öğe hemen başlar, gerisi sırayla açılır') : null, s('chip', 'Ölçütler ', b(crit))));
    panel.append(dh, d('dr-head', s(null, 'Öğe'), s(null, 'Ölçüt'), s(null, 'Boyut'), s(null, 'Bekler'), s(null, '')));
    const body = keepScroll(d('pj-scroll'), `draft-${f.id}`);
    body.style.flex = '1';
    draftRows(f, body, 1);
    if (!list.length) {
      const pl = D.planner;
      body.append(d('pj-empty', pl ? 'Planlayıcı henüz taslak yazmadı. Soldan ona ne istediğini anlat; taslak öğeler burada görünür.' : 'Taslak yok. Bir planlayıcı ajan başlat; bu öğeyi alt öğelere böler, taslak burada görünür.'));
    }
    if (comparePlan && pv.removed && pv.removed.length) {
      body.append(d('h-label rmh', 'Önceki sürümde vardı'));
      for (const x of pv.removed) { body.append(d('dr gone', d('ti', s('grip'), s('tw'), s('num'), s('tx', x.title), s('pmark rm', 'ÇIKARILDI')), s(''), s(''), s(''), s(''))); }
    }
    const addRow = d('dr', d('ti', s('grip'), s('tw'), s('num'), h('span', { class: 'tx faint' }, '+ Öğe ekle')), s(''), s(''), s(''), s(''));
    addRow.classList.add('clk');
    addRow.addEventListener('click', () => act('addChild', f));
    body.append(addRow);
    panel.append(body);
    const df = d('df', btn('Taslağı at', 'ghost', () => act('discardPlan', f)), s('grow'), h('span', { class: 'faint', style: 'font-size:12px;margin-right:6px' }, 'Onaylanınca öğeler projeye yazılır, ', s('mono', P.personal ? '~/.faustian/projects/' : '.faustian/project/')), btn('Yalnız onayla', '', () => act('acceptPlan', f)));
    if (firstReady) { df.append(btn(`Onayla ve ${numText(firstReady)}'i başlat`, 'primary', () => post({ op: 'acceptAndStart', project: P.id, item: f.id, first: firstReady.id }))); }
    for (const x of df.querySelectorAll('button')) { x.disabled = !list.length; }
    panel.append(df);
    return [plannerColumn(f, false), panel];
  }

  // ------------------------------------------------------------------ Akış (4d)

  function fnNode(it, cls2) {
    const [cls] = statusOf(it);
    const kind = it.needsYou ? 'you' : cls === 'ok' ? 'ok' : cls === 'rev' ? 'rev' : cls === 'run' ? 'run' : 'wait';
    const e = d(`fn clk ${kind}${cls2 ? ` ${cls2}` : ''}`);
    const a = d('a', numText(it));
    const chat = lastChat(it);
    if (chat && kind !== 'ok' && kind !== 'wait') { a.append(av(chat, 'xxs')); }
    a.append(s(`ic2${kind === 'wait' ? ' faint' : ''}`, kind === 'ok' ? '✓' : kind === 'run' ? '●' : kind === 'you' ? (it.runtime && it.runtime.question ? 'soru' : 'izin') : kind === 'rev' ? '◐' : it.draft ? 'taslak' : (it.blocked || []).length ? 'sırada' : 'hazır'));
    e.append(a, d('t', it.title));
    e.title = `${numText(it)} ${it.title} · ${statusOf(it)[1]}`;
    e.addEventListener('click', (ev) => { ev.stopPropagation(); ui({ item: it.id }); });
    return e;
  }
  function boxState(it) {
    const all = [it, ...P.under(it.id)];
    if (it.progress && it.progress.complete) { return 'done'; }
    if (all.some((x) => ['running', 'reopened'].includes(x.status) || x.needsYou)) { return 'run'; }
    if ((it.blocked || []).length) { return 'lock'; }
    return '';
  }
  /** One box of Akış: an item with children, its children inside in their order. */
  function flowBox(it, depth) {
    const kids = P.children(it.id);
    const m = modeOf(it) || 'par';
    const inner = depth > 0;
    const box = d(`fbox${inner ? ' in' : ''} ${boxState(it)}${D.sel.item === it.id ? ' sel' : ''}`);
    const bh = d('fbh', s('num', numText(it)), s('nm', it.title));
    const blockers = (it.blocked || []).map((id) => P.byId.get(id)).filter(Boolean);
    if (!inner && blockers.length) { bh.append(s('when', `· ${blockers.map((x) => numText(x)).join(', ')} ${P.depsNeed === 'done' ? 'bitince' : 'kabul edilince'} başlar`)); }
    bh.append(s('grow'), kids.length > 1 ? modeChip(m, true) : '');
    box.append(bh);
    const nested = kids.some((k) => P.children(k.id).length) && depth < 2;
    let wrap;
    if (m === 'seq' && !nested) {
      wrap = d('seqrow');
      // An arrow only where the item really waits for the one before it; a gap where it does not.
      kids.forEach((k, n) => { if (n) { const waits = (k.blockedBy || []).includes(kids[n - 1].id); wrap.append(waits ? d(`mini-arr${['accepted'].includes(kids[n - 1].status) ? ' ok' : ''}`, arrow()) : d('mini-gap')); } wrap.append(fnNode(k)); });
    } else if (m === 'seq') {
      wrap = d('flow col');
      kids.forEach((k, n) => { if (n) { wrap.append(d('varr', varrow())); } wrap.append(P.children(k.id).length ? flowBox(k, depth + 1) : fnNode(k)); });
    } else {
      wrap = d('parcol');
      if (nested) { for (const k of kids) { wrap.append(P.children(k.id).length ? flowBox(k, depth + 1) : fnNode(k)); } }
      else { const r = d('row'); r.style.gap = '8px'; r.style.flexWrap = 'wrap'; for (const k of kids) { r.append(fnNode(k)); } wrap.append(r); }
    }
    box.append(wrap);
    if (!inner && it.progress && it.progress.complete) { box.append(h('div', { class: 'note', style: 'margin-top:10px;color:var(--ok)' }, `✓ ${it.status === 'accepted' ? 'Kabul edildi' : 'Tamam'}${it.updated ? ` · ${hhmm(Date.parse(it.updated))}` : ''}`)); }
    box.addEventListener('click', (ev) => { ev.stopPropagation(); ui({ item: it.id }); });
    return box;
  }
  function storyOf(f) {
    const kids = P.children(f.id);
    const st = d('story', h('span', { class: 'faint', style: 'margin-right:6px' }, 'Başlatınca:'));
    if (!kids.length) { st.append('altında öğe yok.'); return st; }
    const gate = P.depsNeed === 'done' ? 'bitince' : 'kabul edilince';
    const m = modeOf(f) || 'par';
    const name = (k) => b(`${numText(k)} ${k.title}`);
    const inside = (k) => { const km = modeOf(k); const n = P.children(k.id).length; return n > 1 ? ` ${n} işi ${km === 'seq' ? 'sırayla' : 'birlikte'}` : ''; };
    const started = (k) => (['running', 'reopened', 'done', 'toReview', 'accepted'].includes(k.status) || P.under(k.id).some((x) => x.status !== 'todo') ? 'başladı' : 'başlar');
    if (m === 'par') {
      kids.slice(0, 4).forEach((k, n) => { if (n) { st.append(n === kids.length - 1 ? ' ve ' : ', '); } st.append(name(k)); });
      if (kids.length > 4) { st.append(` ve ${kids.length - 4} öğe daha`); }
      st.append(` birlikte ${kids.some((k) => started(k) === 'başladı') ? 'başladı' : 'başlar'}.`);
      return st;
    }
    kids.slice(0, 5).forEach((k, n) => {
      if (n) { st.append(s('sep', '→'), `${numText(kids[n - 1])} ${gate} `); }
      st.append(name(k), `'${inside(k) ? `in${inside(k)}` : ''} ${started(k)}`);
    });
    if (kids.length > 5) { st.append(s('sep', '→'), `${kids.length - 5} adım daha`); }
    st.append('.');
    return st;
  }
  function gantt(f) {
    // Bars from when each item's first chat started to when it finished (or now): what happened, not an estimate.
    const rows = P.children(f.id).map((k) => ({ k, bars: [k, ...P.under(k.id)].filter((x) => isLeaf(x)).map((x) => { const chats = ((x.runtime && x.runtime.chats) || []).filter((c) => c.role === 'worker'); if (!chats.length) { return null; } const start = Math.min(...chats.map((c) => c.started || D.now)); const end = ['accepted', 'done', 'toReview'].includes(x.status) ? Date.parse(x.updated) || D.now : D.now; return { x, start, end: Math.max(end, start + 60000) }; }).filter(Boolean) }));
    const all = rows.flatMap((r) => r.bars);
    if (!all.length) { return null; }
    const t0 = Math.min(...all.map((x) => x.start));
    const t1 = Math.max(D.now, ...all.map((x) => x.end));
    const span = Math.max(3600000, t1 - t0);
    const g = d('gantt', d('row', h('b', { style: 'font-weight:600;font-size:12.5px' }, 'Zaman çizgisi'), h('span', { class: 'faint', style: 'font-size:11.5px' }, '· her öğenin sohbeti başladığından bittiği ana kadar; çalışanlar şimdiye uzanır')));
    g.firstChild.style.marginBottom = '8px';
    const ticks = d('gticks');
    const W = 1000;
    const track = h('div', { style: 'position:relative' });
    const pct = (t) => ((t - t0) / span) * 100;
    const step = span > 12 * 3600000 ? 4 * 3600000 : span > 4 * 3600000 ? 2 * 3600000 : 3600000;
    for (let t = Math.ceil(t0 / step) * step; t <= t1; t += step) { ticks.append(h('span', { style: `left:${pct(t)}%` }, hhmm(t))); }
    g.append(ticks);
    for (const r of rows) {
      if (!r.bars.length) { continue; }
      const gt = d('gt');
      const lanes = Math.min(3, r.bars.length);
      r.bars.slice(0, 3).forEach((bar, n) => {
        const [cls] = statusOf(bar.x);
        const tone = bar.x.needsYou ? 'you' : cls === 'ok' ? 'ok' : cls === 'rev' ? 'rev' : 'run';
        const one = lanes === 1;
        const e = h('i', { class: `gb ${tone}`, style: `left:${pct(bar.start)}%;width:${Math.max(0.6, pct(bar.end) - pct(bar.start))}%;top:${one ? 9 : 6 + n * 8}px;height:${one ? 14 : 6}px`, title: `${numText(bar.x)} ${bar.x.title}` }, one ? bar.x.title : '');
        gt.append(e);
      });
      g.append(d('gr', d('gl', `${numText(r.k)} ${r.k.title} `, modeChip(modeOf(r.k))), gt));
    }
    const now = d('now', s(null, 'şimdi'));
    now.style.left = `calc(136px + 14px + (100% - 164px) * ${pct(D.now) / 100})`;
    g.append(now);
    void W; void track;
    return g;
  }
  function akis() {
    const f = focus();
    const cen = h('section', 'panel cen');
    const ph = d('ph');
    const kids = P.children(f.id);
    const m = modeOf(f);
    const runningAt = kids.findIndex((k) => boxState(k) === 'run');
    const doneN = kids.filter((k) => k.progress && k.progress.complete).length;
    ph.append(f.id === P.rootId ? d('crumb', `${P.title} ›`) : crumb(f), d('row', h('h1', null, f.id === P.rootId ? P.title : f.title), m ? h('span', { style: 'margin-left:6px;display:inline-flex' }, modeChip(m, true)) : null, runningAt >= 0 ? h('span', { class: 'st run', style: 'margin-left:4px' }, h('i'), m === 'seq' ? `Çalışıyor · adım ${runningAt + 1} / ${kids.length}` : `Çalışıyor · ${doneN} / ${kids.length} bitti`) : null, s('grow'), views('akis')), storyOf(f));
    cen.append(ph);
    const canvas = keepScroll(d('fcanvas'), `flow-${f.id}`);
    const flow = d('flow');
    if (!kids.length) { canvas.append(d('pj-empty', 'Altında öğe yok.')); }
    const mm = m || 'par';
    if (mm === 'seq') {
      kids.forEach((k, n) => { if (n) { const prev = kids[n - 1]; flow.append(d(`arr${prev.progress && prev.progress.complete ? ' ok' : boxState(prev) === 'run' ? ' run' : ''}`, arrow())); } flow.append(P.children(k.id).length ? flowBox(k, 0) : fnNode(k)); });
      canvas.append(flow);
    } else if (kids.length) {
      const col = d('parcol');
      for (const k of kids) { col.append(P.children(k.id).length ? flowBox(k, 0) : fnNode(k)); }
      canvas.append(col);
    }
    const g = gantt(f);
    if (g) { canvas.append(g); }
    canvas.append(d('legend2', s('md seq', icon('seq'), 'Sırayla'), s(null, `biri ${P.depsNeed === 'done' ? 'bitince' : 'kabul edilince'} sıradaki başlar`), s('md par', icon('par'), 'Birlikte'), s(null, 'hepsi aynı anda başlar, birbirini beklemez'), h('span', { style: 'margin-left:8px' }, 'Her kutu kendi altındakilere kendi kuralını uygular.')));
    cen.append(canvas);
    return [cen, flowColumn(selected() && P.children(selected().id).length ? selected() : selected() ? P.byId.get(selected().parent) || f : f, selected())];
  }
  function flowColumn(it, picked0) {
    const col = keepScroll(h('aside', 'panel rp3'), `flowcol-${it.id}`);
    const parent = it.id !== P.rootId ? P.byId.get(it.parent) || P.root : null;
    const head = d('blk', h('div', { class: 'faint', style: 'font-size:12px' }, [P.title, ...P.ancestors(it.id).filter((x) => x.id !== P.rootId).map((x) => `${numText(x)} ${x.title}`)].join(' › ') + ' ›'), d('row', s('mono faint', numText(it)), h('b', { style: 'font-size:16px;font-weight:650' }, it.id === P.rootId ? P.title : it.title)));
    head.children[1].style.marginTop = '2px';
    if (parent) {
      const pm = modeOf(parent) || 'par';
      const sibs = P.children(parent.id).filter((x) => x.id !== it.id);
      const blockers = (it.blockedBy || []).map((id) => P.byId.get(id)).filter(Boolean);
      const text = pm === 'par' ? ['Üstü ', b(parent.id === P.rootId ? P.title : parent.title), ' "birlikte" olduğu için, ', sibs.length ? [sibs.slice(0, 2).map((x) => numText(x)).join(' ve '), ' ile aynı anda başlar.'] : 'kendi başına başlar.'] : ['Üstü ', b(parent.id === P.rootId ? P.title : parent.title), ' "sırayla" olduğu için, ', blockers.length ? [b(blockers.map((x) => numText(x)).join(', ')), ` ${P.depsNeed === 'done' ? 'bitince' : 'kabul edilince'} başlar.`] : 'ilk sırada başlar.'];
      head.append(h('div', { class: 'inh2', style: 'margin-top:10px' }, h('span', { class: 'dot', style: `background:var(${pm === 'par' ? '--mode-par' : '--mode-seq'})` }), s(null, text)));
    }
    col.append(head);
    const kids = P.children(it.id);
    const m = modeOf(it);
    const modes = d('blk', h('h3', null, 'Altındakiler nasıl başlasın?'));
    const card = (mode, title, text, ico) => { const c = h('button', { class: `mc${m === mode ? ' on' : ''}`, type: 'button', disabled: kids.length < 2 ? true : null, onclick: () => { if (m !== mode) { post({ op: 'mode', project: P.id, item: it.id, mode }); } } }, d('ico', ico), b(title), s(null, text)); return c; };
    const seqIco = svg('svg', { width: 96, height: 22, viewBox: '0 0 96 22' }, [svg('g', { fill: 'none', style: 'stroke:var(--mode-seq)', 'stroke-width': 1.6, 'stroke-linecap': 'round' }, [svg('rect', { x: 2, y: 5, width: 20, height: 12, rx: 3 }), svg('rect', { x: 38, y: 5, width: 20, height: 12, rx: 3 }), svg('rect', { x: 74, y: 5, width: 20, height: 12, rx: 3 }), svg('path', { d: 'M24 11h11M32 8l3 3-3 3M60 11h11M68 8l3 3-3 3' })])]);
    const parIco = svg('svg', { width: 60, height: 34, viewBox: '0 0 60 34' }, [svg('g', { fill: 'none', style: 'stroke:var(--mode-par)', 'stroke-width': 1.6, 'stroke-linecap': 'round' }, [svg('path', { d: 'M3 3v28' }), svg('path', { d: 'M3 5h10M3 17h10M3 29h10' }), svg('rect', { x: 14, y: 1, width: 40, height: 8, rx: 3 }), svg('rect', { x: 14, y: 13, width: 40, height: 8, rx: 3 }), svg('rect', { x: 14, y: 25, width: 40, height: 8, rx: 3 })])]);
    modes.append(d('mode2', card('seq', 'Sırayla', 'Biri bitince sıradaki başlar. Sırayı aşağıdan değiştir.', seqIco), card('par', 'Birlikte', 'Hepsi aynı anda başlar, birbirini beklemez.', parIco)));
    if (kids.length < 2) { modes.append(d('note', 'İki ya da daha çok alt öğesi olunca seçilir.')); }
    col.append(modes);
    const gate = d('blk', h('h3', null, 'Sıradaki ne zaman başlasın?'), d('segw', h('a', { class: P.depsNeed === 'done' ? 'on' : '' }, 'Önceki bitince'), h('a', { class: P.depsNeed !== 'done' ? 'on' : '' }, 'Önceki kabul edilince')), d('note', '"Bitince": ajan işi bitti dediği an. "Kabul edilince": sen ya da inceleyen ajan onayladığında. Projenin ayarı; proje kurulurken seçilir.'));
    col.append(gate);
    if (kids.length) {
      const ord = d('blk', d('row', h('h3', { class: 'grow', style: 'margin:0' }, 'Sıra'), h('span', { class: 'faint', style: 'font-size:11.5px' }, 'oklarla değiştir')));
      ord.firstChild.style.marginBottom = '10px';
      kids.forEach((k, n) => {
        const up = h('button', { type: 'button', title: 'Yukarı', disabled: n === 0 ? true : null, onclick: (e) => { e.stopPropagation(); post({ op: 'move', project: P.id, item: k.id, dir: -1 }); } }, '▲');
        const down = h('button', { type: 'button', title: 'Aşağı', disabled: n === kids.length - 1 ? true : null, onclick: (e) => { e.stopPropagation(); post({ op: 'move', project: P.id, item: k.id, dir: 1 }); } }, '▼');
        const km = modeOf(k);
        const inner = P.children(k.id).length;
        const name = s('grow', k.title);
        if (km && inner > 1) { name.append(h('span', { class: `md ${km}`, style: 'height:18px;font-size:10.5px;margin-left:4px' }, `${inner} iş ${km === 'seq' ? 'sırayla' : 'birlikte'}`)); }
        // A part with items under it reads from them: done, someone waits on you, or at work.
        const bs = inner ? boxState(k) : '';
        const [cls, word] = !inner ? statusOf(k) : bs === 'done' ? ['ok', 'Bitti'] : P.under(k.id).some((x) => x.needsYou) ? ['you', 'Seni bekliyor'] : bs === 'run' ? ['run', 'Çalışıyor'] : bs === 'lock' ? ['lock', ''] : ['todo', ''];
        const right = ['you', 'run', 'rev', 'ok'].includes(cls) ? h('span', { class: `st ${cls}`, style: 'height:20px' }, h('i'), cls === 'you' ? (inner ? word : k.runtime && k.runtime.question ? 'Soru' : 'İzin') : word) : h('span', { class: 'faint', style: 'font-size:11.5px' }, cls === 'lock' ? 'sırada' : 'hazır');
        const row = d('ord clk', d('mv', up, down), s('k', n + 1), name, right);
        row.addEventListener('click', () => ui({ item: k.id }));
        ord.append(row);
      });
      const parKid = kids.find((k) => modeOf(k) === 'par' && P.children(k.id).length > 1);
      if (parKid) { ord.append(d('note', `${kids.indexOf(parKid) + 1} kendi içinde "birlikte": sırası gelince ${P.children(parKid.id).length} işi aynı anda başlar.`)); }
      col.append(ord);
    }
    // Waits outside the order: dependencies that are not the sibling before.
    const ids = new Set(kids.map((k) => k.id));
    const extra = [];
    for (const k of kids) { for (const id of k.blockedBy || []) { if (!ids.has(id) && P.byId.has(id)) { extra.push([k, P.byId.get(id)]); } } }
    const target = picked0 || it;
    for (const id of target === it ? [] : (target.blockedBy || [])) { const x = P.byId.get(id); if (x && !extra.some(([k, y]) => k.id === target.id && y.id === id) && P.byId.get(target.parent) && !P.children(target.parent).some((sib) => sib.id === id)) { extra.push([target, x]); } }
    const wait = d('blk', h('h3', null, 'Ayrıca beklesin'));
    wait.style.borderBottom = '0';
    for (const [k, x] of extra) {
      wait.append(h('div', { class: 'row', style: 'font-size:12.5px;color:var(--tx2);margin-bottom:6px;flex-wrap:wrap' }, s('chip', `${numText(k)} ${k.title}`), s(null, 'şunu da beklesin:'), s('chip', b(numText(x)), ` ${x.title}`), h('button', { class: 'x', type: 'button', title: 'Kaldır', onclick: () => post({ op: 'unblock', project: P.id, item: k.id, blocker: x.id }) }, '✕')));
    }
    if (!extra.length) { wait.append(h('div', { class: 'faint', style: 'font-size:12px' }, 'Sıranın dışında beklenen bir öğe yok.')); }
    wait.append(d('note', 'Sıranın dışından bir öğeyi beklemek gerektiğinde. Haritada kesik çizgiyle görünür.'));
    const addWait = btn(`+ ${numText(target) || 'Öğe'} için bekleme ekle`, 'ghost', () => act('blockedBy', target));
    addWait.style.marginTop = '10px';
    if (target.id !== P.rootId) { wait.append(d('row', addWait)); }
    col.append(wait);
    return col;
  }

  // ------------------------------------------------------------------ Kadro (4e)

  /** Who works on each item: its own chat and account, or the nearest one above it (↑). */
  function staffOf(it) {
    const own = lastChat(it);
    if (own) { return { chat: own, account: own.account || (it.runtime && it.runtime.account), own: true }; }
    if (it.runtime && it.runtime.account) { return { chat: null, account: it.runtime.account, own: true }; }
    for (const a of P.ancestors(it.id).reverse()) {
      const c = lastChat(a);
      if (c || (a.runtime && a.runtime.account)) { return { chat: c, account: (c && c.account) || a.runtime.account, own: false }; }
    }
    return null;
  }
  function limitCell(acc) {
    if (!acc) { return d('lim'); }
    const full = acc.used >= 100;
    // A zero balance is not a limit: the account works on free models, and says so.
    if (!full && acc.noCredit) { return d('lim', d('bar', h('i', { style: `width:2%;background:${acc.color}` })), h('span', { title: acc.balance || '' }, acc.balance || 'bakiye 0 · ücretsiz modeller kullanılabilir')); }
    const when = acc.opens ? new Date(acc.opens) : null;
    const DAYS = ['Paz', 'Pzt', 'Sal', 'Çar', 'Per', 'Cum', 'Cmt'];
    return d('lim', d('bar', h('i', { style: `width:${Math.max(2, acc.used || 0)}%;background:${full ? 'var(--err)' : acc.color}` })), h('span', { style: full ? 'color:var(--err)' : null }, full ? `dolu${when ? ` · ${DAYS[when.getDay()]} ${hhmm(acc.opens)}` : ''}` : `%${acc.used || 0}${acc.h5 != null ? ' · 5 saat' : ''}`));
  }
  /** Limit dolarsa: Faustian does not switch by itself; the emptiest other account is where you hand over to. */
  function fallbackCell(acc) {
    if (!acc) { return d('iflim'); }
    const others = D.accounts.filter((a) => a.id !== acc.id && (a.used || 0) < 100 && gkey(a.group) === gkey(acc.group)).sort((x, y) => Number(!!x.noCredit) - Number(!!y.noCredit) || (x.tool === acc.tool ? 0 : 1) - (y.tool === acc.tool ? 0 : 1) || (x.used || 0) - (y.used || 0));
    const to = others[0];
    const e = d('iflim', to ? s('faint', 'devret → ') : s('faint', acc.group ? 'bekle; grupta boş hesap yok' : 'bekle; boş hesap yok'));
    if (to) { e.append(logo(to.tool), to.tool === acc.tool ? to.label : `${to.toolName} ${to.label}`); }
    e.title = 'Limit dolunca ajan durur; sohbeti bu hesaba sen devredersin (Özetle ya da Dökümle).';
    return e;
  }
  /** What two group names are compared by, as accountgroups.js does ("İş" is "iş"). */
  const gkey = (g) => String(g || '').replace(/\s+/g, ' ').trim().toLocaleLowerCase('tr-TR');
  const toolDefault = () => h('span', { class: 'inh' }, 'aracın varsayılanı');
  function kadroRows(body) {
    const tool = P.defaults.tool;
    const defAcc = D.accounts.find((a) => a.tool === tool);
    body.append(d('kr par root', d('ti', s('num', '·'), s('tx', 'Proje varsayılanı'), s('by', 'yeni sohbet')), d('who2 inh', 'her öğede yeni ajan'), d('acc3', tool ? logo(tool) : null, defAcc ? defAcc.toolName : tool || '—'), d('mdl', toolDefault()), limitCell(defAcc), fallbackCell(defAcc)));
    const walk = (id, depth) => {
      for (const it of P.children(id)) {
        const st = staffOf(it);
        const acc = st && accountOf(st.account);
        const live = st && st.chat && liveOf(st.chat);
        const ti = d('ti');
        for (let n = 1; n < depth; n++) { ti.append(s('gd')); }
        ti.append(s('num', numText(it)), s('tx', it.title), modeChip(modeOf(it)));
        const row = d(`kr clk${P.children(it.id).length ? ' par' : ''}${D.sel.item === it.id ? ' sel' : ''}`, ti);
        if (!st) { row.append(d('who2 inh', 'proje varsayılanı'), d('acc3 inh', defAcc ? defAcc.toolName : '—'), d('mdl'), d('lim'), d('iflim')); }
        else if (st.own) {
          row.append(d('who2', st.chat ? av(st.chat, 'xs') : null, st.chat ? st.chat.nickname : '—'), d('acc3', acc ? logo(acc.tool) : null, acc ? `${acc.toolName} ${acc.label}` : st.account), d('mdl', live && live.model ? b(live.model) : toolDefault()), limitCell(acc), fallbackCell(acc));
        } else {
          row.append(d('who2 inh', st.chat ? st.chat.nickname : 'üstündeki'), d('acc3 inh', acc ? `${acc.toolName} ${acc.label}` : st.account), d('mdl inh', live && live.model ? live.model : ''), d('lim'), d('iflim inh', ''));
        }
        row.addEventListener('click', () => ui({ item: D.sel.item === it.id ? '' : it.id }));
        row.addEventListener('dblclick', () => act('open', it));
        body.append(row);
        if (P.children(it.id).length && depth < 3) { walk(it.id, depth + 1); }
      }
    };
    walk(focus().id, 1);
  }
  function kadro() {
    const f = focus();
    const cen = h('section', 'panel cen');
    const chats = [f, ...P.under(f.id)].flatMap((x) => (x.runtime && x.runtime.chats) || []);
    const agents = new Set(chats.map((c) => c.nickname || c.sessionId));
    const accs = new Set(chats.map((c) => c.account).filter(Boolean));
    const models = new Set(chats.map((c) => liveOf(c)).filter((x) => x && x.model).map((x) => x.model));
    const talk = btn('', '', () => ui({ view: 'sohbet' }));
    talk.append(s('ember', '✦'), 'Planlayıcıyla konuş');
    cen.append(d('ph', f.id === P.rootId ? d('crumb', `${P.title} ›`) : crumb(f), d('row', h('h1', null, f.id === P.rootId ? P.title : f.title), modeOf(f) ? h('span', { style: 'margin-left:6px;display:inline-flex' }, modeChip(modeOf(f))) : null, s('grow'), views('kadro'), talk), d('sum', s('chip', b(agents.size), ' ajan'), s('chip', b(accs.size), ' hesap'), s('chip', b(models.size), ' model'), s('chip', 'Ayarlayan: ', b('sen'), ' (öğeyi başlatırken)'), s('grow'), h('span', { class: 'faint', style: 'font-size:11.5px' }, s('inh'), 'üstünden geliyor · kalın: burada ayarlandı'))));
    cen.append(d('kr-head', s(null, 'Öğe'), s(null, 'Ajan'), s(null, 'Hesap'), s(null, 'Model'), s(null, 'Hesap limiti'), s(null, 'Limit dolarsa')));
    const body = keepScroll(d('pj-scroll'), `kadro-${f.id}`);
    body.style.flex = '1';
    kadroRows(body);
    cen.append(body);
    return [cen, accountsColumn()];
  }
  /** After a handover: which item's agent went to which account, at the top of Kadro (4e). */
  function handoverCard() {
    const ho = D.staffing && D.staffing.handover;
    if (!ho) { return null; }
    return d('hocard', b(`Devir · ${hhmm(ho.at)}`), ' — ', `${ho.number ? `${ho.number} ` : ''}${ho.title}'ın ajanı `, b(ho.from), ` (${ho.fromAccount}) işi `, b(ho.to), ' hesabına devretti; ', b(ho.toNickname), ' devir notuyla devam ediyor. Öğenin sohbeti eskisi olarak kalır.');
  }
  function accountsColumn() {
    const col = keepScroll(h('aside', 'panel rp3'), 'accounts');
    const ho = handoverCard();
    if (ho) { col.append(d('blk', ho)); }
    // The accounts by the group the user put them in (Hesaplar sets it; an agent starts agents only
    // with accounts of its own group). Accounts with no group come last; a click changes the group.
    const blk = d('blk', h('h3', null, 'Gruplar ve limitler', h('span', { class: 'faint', style: 'font-weight:400;font-size:11.5px;margin-left:auto' }, '5 saat · hafta')));
    const names = [...new Map(D.accounts.filter((a) => a.group).map((a) => [gkey(a.group), a.group])).values()].sort((x, y) => x.localeCompare(y, 'tr'));
    const sets = names.map((g) => [g, D.accounts.filter((a) => gkey(a.group) === gkey(g))]);
    const loose = D.accounts.filter((a) => !a.group);
    if (loose.length) { sets.push([names.length ? 'Grubu yok' : 'Hesaplar', loose]); }
    for (const [g, list] of sets) {
      blk.append(d('grp', g, s('faint', ` · ${list.length} hesap`)));
      for (const a of list) {
        const full = a.used >= 100;
        const row = d(`ga clk${full ? ' full' : ''}`, logo(a.tool), d(null, `${a.toolName} ${a.label}`, a.plan ? s('faint', ` · ${a.plan}`) : null, d('bar', h('i', { style: `width:${Math.max(2, a.used || 0)}%;background:${full ? 'var(--err)' : a.color}` }))), s('p', full ? 'dolu' : a.noCredit ? 'bakiye 0' : a.h5 != null || a.week != null ? `${a.h5 ?? '–'} · ${a.week ?? '–'}` : `${a.used || 0}`));
        row.title = a.noCredit && a.balance ? `${a.balance} · Grubunu değiştir` : 'Grubunu değiştir';
        row.addEventListener('click', () => post({ op: 'group', account: a.id }));
        blk.append(row);
      }
    }
    if (D.accounts.length && !names.length) { blk.append(d('gnote faint', 'Hesapları gruplara ayırırsan (iş, kişisel), ajanlar yalnız kendi grubundaki hesaplarla ajan başlatır. Bir hesaba tıkla.')); }
    if (!D.accounts.length) { blk.append(h('div', { class: 'faint', style: 'font-size:12px' }, 'Hesap yok.')); }
    col.append(blk);
    const rules = d('blk', h('h3', null, 'Limit dolunca'));
    [['Ajan durur', '; sohbet ve öğesi olduğu gibi kalır.'], ['Sohbeti başka hesaba devredersin', ': Özetle (ajan devir notu yazar, bu hesaptan düşer) ya da Dökümle (kullanım harcamaz, limitteyken de çalışır).'], ['Yeni ajan devir notuyla devam eder', '; Kadro\'da Limit dolarsa sütunu aynı gruptaki en boş hesabı gösterir.']].forEach(([x, y], n) => rules.append(d('rule', s('rn', String(n + 1)), d(null, b(x), y))));
    col.append(rules);
    const who = d('blk', h('h3', null, 'Kim ayarlayabilir'), d('kv2', s(null, 'Sen'), s('faint', 'hesabı, grubu, modeli, devri'), s(null, 'Planlayıcı ajan'), s('faint', 'yalnız taslağı; hesap atayamaz'), s(null, 'Ajanlar (MCP)'), s('faint', 'hesapları okur; yalnız kendi grubundaki hesapla ajan başlatır')));
    who.style.borderBottom = '0';
    col.append(who);
    return col;
  }

  // ------------------------------------------------------------------ Kadro sohbeti (4f)

  function staffCard() {
    const card = d('staff', d('sh', h('b', { style: 'font-weight:600' }, 'Kim ne kullanacak'), h('span', { class: 'faint' }, ` · ${P.title}`), s('grow')));
    const table = h('table');
    table.append(h('tr', null, ...['Öğe', 'Ajan', 'Hesap', 'Model', 'Limit dolarsa'].map((x) => h('th', null, x))));
    const md = ['| Öğe | Ajan | Hesap | Model | Limit dolarsa |', '|---|---|---|---|---|'];
    // Each sub-project, then the items under it that have their own agent; the rest is in Kadro.
    let n = 0;
    let hidden = 0;
    const row = (it, sub) => {
      if (n >= 16) { hidden++; return; }
      n++;
      const st = staffOf(it);
      const own = st && st.own;
      const acc = own && accountOf(st.account);
      const live = own && st.chat && liveOf(st.chat);
      const under = own ? [] : [...new Set(P.under(it.id).map((x) => lastChat(x)).filter(Boolean).map((c) => c.nickname).filter(Boolean))];
      const who = own ? (st.chat ? st.chat.nickname : '—') : under.length ? `${under.slice(0, 2).join(', ')}${under.length > 2 ? ` +${under.length - 2}` : ''}` : '—';
      const fb = own && acc ? fallbackCell(acc) : null;
      table.append(h('tr', sub ? 'sub' : null, h('td', null, s('num', numText(it)), it.title), h('td', own ? null : 'inh3', who), h('td', own ? null : 'inh3', acc ? logo(acc.tool) : null, acc ? `${acc.toolName} ${acc.label}` : own ? st.account : '—'), h('td', own ? null : 'inh3', live && live.model ? live.model : own ? '↑ aracın varsayılanı' : '—'), h('td', own ? null : 'inh3', fb || '—')));
      md.push(`| ${`${numText(it)} ${it.title}`.trim()} | ${who} | ${acc ? `${acc.toolName} ${acc.label}` : own ? st.account : '—'} | ${live && live.model ? live.model : '—'} | ${fb ? fb.textContent : '—'} |`);
    };
    for (const top of P.children(P.rootId)) {
      row(top, false);
      for (const x of P.under(top.id)) { if (lastChat(x)) { row(x, true); } }
    }
    card.append(table, d('sf', btn('Projede aç · Kadro', 'sm', () => ui({ view: 'kadro' })), btn('Markdown olarak kopyala', 'sm ghost', () => post({ op: 'copy', text: md.join('\n').replace(/\|/g, '|') })), s('grow'), h('span', { class: 'faint', style: 'font-size:11.5px' }, `Gri olanlar altındaki ajanlar${hidden ? ` · ${hidden} satır daha gizli` : ''}`)));
    return card;
  }
  /**
   * Bu sohbetin proje araçları (4f): the MCP tools a chat really has for a project, with their right;
   * what the drawing asks for but Faustian has no tool for is a grey row, said in words, "henüz yok".
   */
  function projectTools() {
    const blk = d('blk', h('h3', null, 'Bu sohbetin proje araçları'));
    const LV = { read: ['read', 'okur'], start: ['ask', 'başlatır'], projects: ['write', 'proje kurar'], message: ['write', 'mesaj'] };
    const ABOUT = { list_accounts: 'Hesaplar, araçları ve kullanımları', list_projects: 'Projeler ve sohbet klasörleri', list_chats: 'Açık sohbetler: kim hangi öğede', start_agent: 'Bir hesapla yeni ajan başlatır', create_project: 'Bir klasörde yeni proje kurar' };
    for (const t of D.tools.filter((x) => ABOUT[x.tool])) { const [cls, word] = LV[t.grant] || ['write', t.grant]; blk.append(d('mt', h('code', null, t.tool), s(`lv ${cls}`, word), d('d', ABOUT[t.tool]))); }
    blk.append(d('mt', h('code', null, 'faustian-items'), s('lv ask', 'taslakta'), d('d', 'Taslak öğeleri yazar (metin bloğuyla; onayı sen verirsin)')));
    for (const x of ['Kadroyu okur ve yazar (öğeye ajan, hesap, model)', 'Başlama sırasını ayarlar', 'Öğeyi atandığı ajanla başlatır', 'Hesabı başka gruba taşır']) { blk.append(d('mt none', s('d0', x), s('lv off', 'henüz yok'))); }
    return blk;
  }
  /** Atama kuralları (4f): how Faustian really picks an item's account. */
  function assignRules() {
    const blk = d('blk', h('h3', null, 'Atama kuralları'));
    for (const x of ['Bir öğe başlarken hesabını sen seçersin; öğenin son kullandığı hesap önce gelir.', 'Alt öğeler, kendi sohbeti olana kadar üstündekinin ajanını ve hesabını gösterir (↑).', 'Model, hesabın aracındaki seçimdir; seçilmediyse aracın varsayılanı.', 'Planlayıcı hesap atamaz; kadroyu okur, taslağı yazar.', 'Bir ajan yalnız kendi grubundaki hesapla ajan başlatır; grubu Hesaplar\'da sen verirsin.']) { blk.append(d('rule', s('rn', '·'), d(null, x))); }
    return blk;
  }
  function sohbet() {
    const root = P.root;
    const right = keepScroll(h('aside', 'panel rp3'), 'sohbet-right');
    const tabs = d('tabs');
    for (const [k, label] of [['proje', 'Proje'], ['mcp', 'MCP']]) { tabs.append(h('a', { class: rightTab === k ? 'on' : '', onclick: () => { rightTab = k; draw(); } }, label)); }
    right.append(tabs);
    if (rightTab === 'mcp') {
      right.append(projectTools(), assignRules());
    } else if (rightTab === 'tum') {
      const blk = d('blk', h('h3', null, 'Bu sohbetin araçları'));
      const LV = { read: ['read', 'okur'], message: ['write', 'mesaj'], start: ['ask', 'başlatır'], permissions: ['ask', 'izin'], control: ['write', 'ayar'], projects: ['write', 'proje'], items: ['write', 'öğe'], jobs: ['ask', 'işler'], jobsAdmin: ['write', 'iş ayarı'] };
      // The tools' own descriptions are written for agents, in English; the page says them in Turkish.
      const ABOUT = { list_chats: 'Açık sohbetler ve durumları', read_chat: 'Bir sohbetin yazışması', list_accounts: 'Hesaplar ve araçları', list_projects: 'Projeler ve sohbet klasörleri', send_message: 'Bir sohbete mesaj yollar', wait_reply: 'Yollanan mesajın cevabını bekler', stop: 'Çalışan turu durdurur', answer_permission: 'Bir izin sorusunu cevaplar', start_agent: 'Bir hesapla yeni ajan başlatır', create_project: 'Bir klasörde yeni proje kurar', list_machines: 'Bağlı bilgisayarlar', list_jobs: 'İşler ve sıradaki çalışmaları', create_job: 'Yeni iş tanımlar', update_job: 'Bir işi değiştirir', run_job: 'Bir işi şimdi çalıştırır', job_history: 'Bir işin geçmiş çalışmaları', get_run: 'Bir çalışmanın ayrıntısı', cancel_run: 'Bir çalışmayı durdurur' };
      for (const t of D.tools) { const [cls, word] = LV[t.grant] || ['write', t.grant]; blk.append(d('mt', h('code', null, t.tool), s(`lv ${cls}`, word), ABOUT[t.tool] ? d('d', ABOUT[t.tool]) : null)); }
      if (!D.tools.length) { blk.append(h('div', { class: 'faint', style: 'font-size:12px' }, 'Araç listesi alınamadı.')); }
      blk.append(d('note', 'Faustian\'ın MCP sunucusu her sohbete bu araçları verir; öğe işlemleri ajanın sohbetinden metin satırlarıyla da yapılır.'));
      right.append(blk);
    } else {
      const pr = root.progress || { done: 0, total: 0 };
      right.append(d('blk', h('h3', null, P.title), d('kv', s(null, 'Klasör'), s('mono', P.folder), s(null, 'Ana dal'), s('mono', P.baseBranch), s(null, 'İlerleme'), s(null, `${pr.done} / ${pr.total}`), s(null, 'Bekler'), s(null, P.depsNeed === 'done' ? 'önceki bitince' : 'önceki kabul edilince'))));
    }
    // Son değişiklikler: the assignments, newest first (who took which item with which account).
    const ch = d('blk', h('h3', null, 'Son değişiklikler'));
    ch.style.borderBottom = '0';
    const ROLE = { worker: 'aldı', planner: 'planlıyor', reviewer: 'inceliyor' };
    for (const c of ((D.staffing && D.staffing.changes) || []).slice(0, 8)) {
      const acc = accountOf(c.account);
      ch.append(d('chg2', s('tm', c.at ? hhmm(c.at) : ''), s(null, b(c.nickname || 'Ajan'), ` ${c.number ? `${c.number} ` : ''}${c.title} · ${ROLE[c.role] || c.role}`, s('faint', ` · ${acc ? `${acc.toolName} ${acc.label}` : c.account}`))));
    }
    if (!((D.staffing && D.staffing.changes) || []).length) { ch.append(h('div', { class: 'faint', style: 'font-size:12px' }, 'Henüz atama yok.')); }
    right.append(ch);
    return [plannerColumn(root, true), right];
  }

  // ------------------------------------------------------------------ the page


  // ------------------------------------------------------------------ İnceleme (9-inceleme), a work item's review

  const openReview = (it) => ui({ project: P.id, item: it.id, view: 'inceleme' });
  let reviewTab = 'olcut';
  const since = (iso) => { const t = typeof iso === 'number' ? iso : Date.parse(iso); if (!t) { return ''; } const m = Math.max(0, Math.round((D.now - t) / 60000)); return m < 1 ? 'şimdi' : m < 60 ? `${m} dk önce` : m < 1440 ? `${Math.round(m / 60)} sa önce` : `${Math.round(m / 1440)} gün önce`; };
  /** Comments written on diff lines, per item: `item -> [{ file, line, text }]`; they go out with Yeniden aç. */
  const lineNotes = new Map();
  let noteAt = null; // { item, file, line } where a comment is being written

  function reviewQueueColumn() {
    const col = h('aside', 'panel rq');
    col.append(d('row rqh', s('h-label grow', 'İnceleme kuyruğu'), s('faint', D.queue.length)));
    const list = keepScroll(d('rql'), 'review-queue');
    if (!D.queue.length) { list.append(d('none', 'İncelenecek öğe yok.')); }
    for (const q of D.queue) {
      const p0 = q.project === P.id ? P : indexProject(D.projects.find((x) => x.id === q.project) || { items: [] });
      const it = p0.byId && p0.byId.get(q.item);
      if (!it) { continue; }
      const saved = P; P = p0;
      const chat = lastChat(it);
      const crit = it.criteria || [];
      const met = q.met;
      const row = d(`qi clk${D.sel.item === it.id ? ' on' : ''}`, chat ? av(chat, 'sm', true) : d('av sm', '·'), d(null, d('n', `${numText(it) ? `${numText(it)} ` : ''}${it.title}`), d('s', crit.length ? s(`cr ${met === crit.length ? 'ok' : 'part'}`, `${met}/${crit.length} ölçüt`) : null, [q.files !== null ? `${q.files} dosya` : '', q.project === saved.id ? since(it.updated) : q.projectTitle].filter(Boolean).join(' · '))));
      P = saved;
      row.addEventListener('click', () => ui({ project: q.project, item: it.id, view: 'inceleme' }));
      list.append(row);
    }
    col.append(list, d('rqf', 'Kabul edilen öğe kuyruktan çıkar; yeniden açılan, ajanına geri gider.'));
    return col;
  }

  /** "Ölçütler": each criterion with what the worker claimed and what the reviewer found. */
  function criteriaList(it, R) {
    const box = d('critlist');
    const crit = it.criteria || [];
    if (!crit.length) { box.append(d('pj-empty', 'Bu öğenin kabul ölçütü yok. Öğenin sayfasından ekleyebilirsin.')); }
    const rv = R.review && R.review.criteria || [];
    crit.forEach((c, n) => {
      const claim = R.claims[n];
      const seen = rv[n];
      const bad = seen ? !seen.met : !c.done && claim && !claim.met;
      const ok = seen ? seen.met : c.done || (claim && claim.met);
      const row = d(`ci${bad ? ' warn' : ''}`, s(`ck ${ok ? 'ok' : bad ? 'no' : 'open'}`, ok ? '✓' : bad ? '!' : '○'));
      const body = d(null, c.text);
      if (claim && claim.evidence) { body.append(d('e', b('Ajan: '), claim.evidence)); }
      if (seen && seen.evidence) { body.append(d('e', b('İnceleyici: '), seen.evidence)); }
      if (!claim && !seen) { body.append(d('e', ok ? 'İşaretli' : 'Henüz kanıt yok')); }
      row.append(body, d('ev', claim ? s(null, claim.met ? 'ajan: tamam' : 'ajan: eksik') : null, seen ? s(null, seen.met ? 'inceleyici: tamam' : 'inceleyici: eksik') : null));
      box.append(row);
    });
    for (const f of (R.review && R.review.findings) || []) {
      box.append(d('ci warn', s('ck no', '!'), d(null, f.text, d('e', b('İnceleyici: '), `${f.severity === 'high' ? 'önemli' : f.severity === 'low' ? 'küçük' : 'orta'} bulgu`)), d('ev', f.file ? s(null, `${f.file.split('/').pop()}${f.line ? `:${f.line}` : ''}`) : null)));
    }
    return box;
  }

  /** One file of the branch's diff, with the reviewer's findings and the user's comments on their lines. */
  function diffFile(it, R, f, focus) {
    const notes = (lineNotes.get(it.id) || []).filter((x) => x.file === f.path);
    const finds = ((R.review && R.review.findings) || []).filter((x) => x.file && (f.path === x.file || f.path.endsWith(`/${x.file}`) || x.file.endsWith(f.path)));
    const box = d('diff');
    box.append(d('dfh', s('f grow', f.from ? `${f.from} → ${f.path}` : f.path), f.status === 'A' ? s('faint', 'yeni') : f.status === 'D' ? s('faint', 'silindi') : null, s('plus', `+${f.add}`), s('minus', `−${f.del}`), notes.length + finds.length ? s('faint', `· ${notes.length + finds.length} yorum`) : null));
    const code = d('code');
    const thread = (line) => {
      const here = [...finds.filter((x) => x.line === line).map((x) => ({ who: 'İnceleyici', text: x.text, rv: true })), ...notes.filter((x) => x.line === line).map((x) => ({ who: 'Sen', text: x.text }))];
      const writing = noteAt && noteAt.item === it.id && noteAt.file === f.path && noteAt.line === line;
      if (!here.length && !writing) { return null; }
      const t = d('thread');
      here.forEach((x, i) => { const w = d('who3', h('div', { class: 'av xs', style: `--c:var(${x.rv ? '--a-blue' : '--ember'})` }, x.rv ? 'İN' : 'S'), b(x.who)); t.append(d(i ? 'rep' : null, w, d(null, x.text))); });
      if (writing) {
        const key = `note-${it.id}`;
        const ta = field('textarea', key, { rows: 2, placeholder: `${line}. satıra yorum… (Enter ile ekle)` });
        const save = () => { const v = (texts.get(key) || '').trim(); if (!v) { return; } texts.delete(key); lineNotes.set(it.id, [...(lineNotes.get(it.id) || []), { file: f.path, line, text: v }]); noteAt = null; draw(); };
        ta.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); save(); } if (e.key === 'Escape') { noteAt = null; draw(); } });
        t.append(d(here.length ? 'rep' : null, ta, d('row', s('grow'), btn('Vazgeç', 'sm ghost', () => { noteAt = null; draw(); }), btn('Ekle', 'sm primary', save))));
      }
      return t;
    };
    // With focus, only the lines around the comments are shown (the Ölçütler tab), as the mockup does.
    const marks = [...finds.map((x) => x.line), ...notes.map((x) => x.line)].filter(Boolean);
    const near = (n) => !focus || !marks.length || marks.some((m) => Math.abs(m - n) <= 3);
    let gap = false;
    for (const l of f.lines) {
      if (focus && marks.length) {
        if (l.m === '@' || !l.n || !near(l.n)) { gap = true; continue; }
        if (gap && code.childNodes.length) { code.append(d('hunk', '⋯')); }
        gap = false;
      }
      if (l.m === '@') { code.append(d('hunk', l.t ? `@@ ${l.t}` : '@@')); continue; }
      const row = d(`${l.m === '+' ? 'add' : l.m === '-' ? 'del' : ''}${l.n ? ' clk' : ''}`, s('ln', l.n || ''), s('mk', l.m === ' ' ? '' : l.m), document.createTextNode(l.t));
      if (l.n) { row.title = 'Bu satıra yorum yaz'; row.addEventListener('click', () => { noteAt = { item: it.id, file: f.path, line: l.n }; draw(); }); }
      code.append(row);
      const t = l.n ? thread(l.n) : null;
      if (t) { code.append(t); }
    }
    if (f.more && !focus) { code.append(d('hunk', `… ${f.more} satır daha`)); }
    box.append(code);
    return box;
  }

  function inceleme() {
    const R = D.review;
    const it = R && P.byId.get(R.item);
    if (!it) {
      const cen = h('section', 'panel cen rvc');
      cen.append(d('pj-empty', 'İncelenecek öğe yok. Bir ajan işini bitirince burada görünür.'));
      return [reviewQueueColumn(), cen, h('aside', 'panel rp4')];
    }
    const cen = h('section', 'panel cen rvc');
    const worker = R.worker;
    const acc = worker && accountOf(worker.account);
    const live = worker && liveOf(worker);
    const [tone, word] = it.status === 'accepted' ? ['run', 'KABUL'] : it.status === 'reopened' ? ['ember', 'YENİDEN AÇILDI'] : it.status === 'running' ? ['ember', 'ÇALIŞIYOR'] : it.status === 'todo' ? ['idle', 'PLANLANDI'] : it.status === 'dropped' ? ['idle', 'BIRAKILDI'] : ['wait', 'İNCELEMEDE'];
    const meta = d('meta');
    if (worker) { meta.append(av(worker, 'xs'), h('span', { style: 'font-size:12.5px' }, worker.nickname || 'Ajan')); }
    if (acc) { meta.append(s('chip', logo(acc.tool), b(`${acc.toolName} ${acc.label}`), live && live.model ? ` · ${live.model}` : '')); }
    if (it.branch) { meta.append(s('chip', icon('branch'), b(it.branch), ` → ${R.base}`)); }
    if (R.files.length) { meta.append(s('chip', s('plus', `+${R.add}`), s('minus', `−${R.del}`), ` · ${R.files.length} dosya`)); }
    if (R.since) { const mins = Math.max(1, Math.round((D.now - R.since) / 60000)); meta.append(s('chip', mins < 60 ? `${mins} dk` : `${Math.round(mins / 60)} sa`)); }
    // The way back to the project: its views (none lit), and the path, which opens the view left last.
    cen.append(d('ph', d('row', crumb(it, false, { item: '', view: backView }), s('grow'), views('')), d('row', h('h1', { class: 'grow' }, `${numText(it) ? `${numText(it)} ` : ''}${it.title}`), s(`tag ${tone}`, word)), meta));
    const crit = it.criteria || [];
    const metN = crit.filter((c, n) => (R.review && R.review.criteria[n] ? R.review.criteria[n].met : c.done || (R.claims[n] && R.claims[n].met))).length;
    const tabs = d('tabs');
    const TABS = [['olcut', 'Ölçütler', crit.length ? `${metN}/${crit.length}` : ''], ['degisiklik', 'Değişiklikler', R.files.length || ''], ['test', 'Testler', R.tests.length || ''], ['sohbet', 'Sohbet', '']];
    if (!TABS.some((t) => t[0] === reviewTab)) { reviewTab = 'olcut'; }
    for (const [k, label, n] of TABS) { tabs.append(h('a', { class: reviewTab === k ? 'on' : '', onclick: () => { reviewTab = k; draw(); } }, label, n !== '' ? h('small', null, String(n)) : null)); }
    cen.append(tabs);
    const body = keepScroll(d('rvb'), `review-${it.id}-${reviewTab}`);
    if (reviewTab === 'olcut') {
      body.append(criteriaList(it, R));
      // The files the reviewer pointed at, so the finding and its code are seen together.
      const pointed = R.files.filter((f) => ((R.review && R.review.findings) || []).some((x) => x.file && (f.path === x.file || f.path.endsWith(`/${x.file}`))) || (lineNotes.get(it.id) || []).some((x) => x.file === f.path));
      const mine = (f) => ((lineNotes.get(it.id) || []).some((x) => x.file === f.path) ? 0 : 1);
      pointed.sort((x, y) => mine(x) - mine(y));
      for (const f of pointed.slice(0, 3)) { body.append(diffFile(it, R, f, true)); }
    } else if (reviewTab === 'degisiklik') {
      if (R.loading) { body.append(d('pj-empty', 'Değişiklikler okunuyor…')); }
      else if (!R.files.length) { body.append(d('pj-empty', R.diffError || `${R.base} dalına göre değişiklik yok.`)); }
      for (const f of R.files) { body.append(diffFile(it, R, f)); }
    } else if (reviewTab === 'test') {
      if (!R.tests.length) { body.append(d('pj-empty', 'Ajanın sohbetinde test çalıştırılmamış (ya da sohbet kapalı).')); }
      for (const t of R.tests) { body.append(d('trow', s(`dot ${t.status === 'completed' ? 'ok' : t.status === 'failed' ? 'err' : 'run'}`), h('code', { class: 'grow' }, t.cmd), s('faint', t.status === 'completed' ? 'geçti' : t.status === 'failed' ? 'kaldı' : 'sürüyor'))); }
    } else {
      if (!R.messages.length) { body.append(d('pj-empty', worker ? 'Ajanın sohbeti kapalı.' : 'Bu öğenin sohbeti yok.')); }
      for (const m of R.messages) {
        if (m.kind === 'user') { body.append(d('me2', m.text)); } else if (m.kind === 'agent' && m.text) { body.append(d('ag3', worker ? av(worker, 'xs') : null, d('body', m.text))); }
      }
      if (worker) { body.append(d('row', btn('Sohbete dön', 'sm', () => post({ op: 'openChat', project: P.id, item: it.id, role: 'worker' })))); }
    }
    cen.append(body);
    // Kabul et / Yeniden aç: what happens next, said plainly.
    const notes = lineNotes.get(it.id) || [];
    const key = `reopen-${it.id}`;
    const nx = d('nx grow');
    const can = ['done', 'toReview'].includes(it.status);
    if (!can) { nx.append(DECIDED[it.status] || DECIDED.todo); } else if (R.waiting.length) { nx.append('Kabul edilince sırada bekleyen ', b(R.waiting.map((x) => `${x.number} ${x.title}`.trim()).join(', ')), ' başlayabilir.'); } else { nx.append('Kabul edilince öğe biter; dalı birleştirmek sana kalır.'); }
    if (can) { nx.append(h('br'), s('faint', `Yeniden açılırsa yorumlar ${worker ? worker.nickname || 'ajana' : 'ajana'}${worker ? '\'e' : ''} gider.`)); }
    const reopenText = () => [...notes.map((x) => `- ${x.file}:${x.line} ${x.text}`), (texts.get(key) || '').trim()].filter(Boolean).join('\n');
    const reopen = btn(notes.length ? `Yeniden aç · ${notes.length} yorumla` : 'Yeniden aç', '', (e) => {
      const text = reopenText();
      if (!text) { const ta = document.querySelector(`[data-keep="${key}"]`); if (ta) { ta.focus(); } return; }
      e.disabled = true; texts.delete(key); lineNotes.delete(it.id); act('reopen', it, { text });
    });
    const accept = btn('Kabul et', 'primary', (e) => { e.disabled = true; act('accept', it); });
    reopen.disabled = !can; accept.disabled = !can;
    const say = field('textarea', key, { rows: 1, placeholder: 'Ajana not… (Yeniden aç ile gider)' });
    cen.append(d('decide', nx, say, reopen, accept));
    return [reviewQueueColumn(), cen, reviewRight(it, R)];
  }

  /** What the review page says once the item is no longer waiting for a decision. */
  const DECIDED = { accepted: 'Kabul edildi; dalı birleştirmek sana kalır.', reopened: 'Yeniden açıldı; ajan üzerinde çalışıyor.', running: 'Ajan üzerinde çalışıyor; bitince burada incelenir.', dropped: 'Bu öğe bırakıldı.', todo: 'Henüz başlamadı; bitince burada incelenir.' };
  function reviewRight(it, R) {
    const col = keepScroll(h('aside', 'panel rp4'), 'review-right');
    const blk = d('blk', h('h3', null, 'İnceleyici ajan'));
    const rv = R.reviewer;
    if (rv) {
      const acc = accountOf(rv.account);
      const live = liveOf(rv);
      const box = d('rvbox', d('row', av(rv, 'sm', true), b(rv.nickname || 'İnceleyici'), s('faint', ` · ${[live && live.model, acc ? `${acc.toolName} ${acc.label}` : rv.account].filter(Boolean).join(' · ')}`)));
      const r = R.review;
      if (r) {
        const cm = r.criteria.filter((c) => c.met).length;
        const sum = d('sum');
        if (r.criteria.length) { sum.append('Ölçütleri tek tek denedi: ', b(`${cm}'i tamam`), ...(r.criteria.length - cm ? [', ', b(`${r.criteria.length - cm}'i eksik`)] : []), '. '); }
        if (r.findings.length) { sum.append(b(`${r.findings.length} bulgu`), ' yazdı. '); }
        if (r.verdict) { sum.append(r.verdict === 'accept' ? 'Kabul öneriyor' : 'Yeniden açılmasını öneriyor', r.applied ? ' (uyguladı).' : '; karar senin.'); }
        if (r.comment) { sum.append(d('cm', r.comment)); }
        if (!sum.childNodes.length) { sum.append('İncelemesini yazdı.'); }
        box.append(sum);
      } else {
        box.append(d('sum', live && live.state === 'running' ? 'İnceliyor…' : 'Henüz bir sonuç yazmadı.'));
      }
      box.append(d('row', s('grow'), btn('Sohbeti aç', 'sm ghost', () => post({ op: 'openChat', project: P.id, item: it.id, role: 'reviewer' }))));
      blk.append(box);
    } else if (!['done', 'toReview'].includes(it.status)) {
      blk.append(d('rvbox', d('sum', it.status === 'accepted' ? 'Öğe kabul edildi; inceleme gerekmiyor.' : 'İnceleme, ajan işini bitirince başlatılabilir.')));
    } else {
      blk.append(d('rvbox', d('sum', 'Başka bir ajan bu öğeyi ölçütlerine göre inceleyebilir; bulduklarını burada ve satırların altında görürsün.'), d('row', s('grow'), btn('İnceleyen ajan başlat', 'sm primary', () => act('askReviewer', it)))));
    }
    col.append(blk);
    if (R.tests.length) {
      const tb = d('blk', h('h3', null, 'Testler'));
      const g = d('tst');
      for (const t of R.tests.slice(-5)) { g.append(h('span', { class: 'mono ell' }, t.cmd), s(t.status === 'completed' ? 'okc' : t.status === 'failed' ? 'errc' : 'wc', t.status === 'completed' ? 'geçti' : t.status === 'failed' ? 'kaldı' : 'sürüyor')); }
      tb.append(g);
      col.append(tb);
    }
    const fb = d('blk', h('h3', null, 'Değişen dosyalar'));
    if (!R.files.length) { fb.append(d('faint', R.loading ? 'Okunuyor…' : R.diffError || 'Değişiklik yok.')); }
    const g = d('tst');
    for (const f of R.files.slice(0, 8)) {
      const name = h('span', { class: 'mono ell clk' }, f.path.split('/').slice(-2).join('/'));
      name.title = f.path;
      name.addEventListener('click', () => { reviewTab = 'degisiklik'; draw(); });
      g.append(name, h('span', { class: 'mono' }, s('plus', `+${f.add}`), f.del ? s('minus', ` −${f.del}`) : ''));
    }
    fb.append(g);
    if (R.files.length > 8) { fb.append(d('faint', `ve ${R.files.length - 8} dosya daha`)); }
    col.append(fb);
    return col;
  }

  const VIEWS = { agac, pano, harita, akis, kadro, planla, sohbet, inceleme };
  /** The view the review page was opened from: its path leads back there. */
  let backView = 'agac';
  let lastState = null;
  function draw() { if (lastState) { lastState.redraw(); } }

  // ⌘Z in Planla, outside a text box: the draft goes back a version.
  document.addEventListener('keydown', (e) => {
    if (!(e.metaKey || e.ctrlKey) || e.shiftKey || e.key.toLowerCase() !== 'z') { return; }
    if (!D || !P || D.sel.view !== 'planla' || !D.plan || !D.plan.canUndo || !document.querySelector('.pj.v-planla')) { return; }
    const t = e.target;
    if (t && (t.tagName === 'TEXTAREA' || t.tagName === 'INPUT' || t.isContentEditable)) { return; }
    e.preventDefault();
    post({ op: 'undoPlan', project: P.id, item: focus().id });
  });

  F.register('projeler', (data, state) => {
    const active = document.activeElement && document.activeElement.dataset ? document.activeElement.dataset.keep : '';
    const caret = active && typeof document.activeElement.selectionStart === 'number' ? document.activeElement.selectionStart : 0;
    D = data;
    const sel = data.sel || {};
    const p = (data.projects || []).find((x) => x.id === sel.project) || (data.projects || [])[0];
    const view = VIEWS[sel.view] ? sel.view : 'agac';
    const page = d(`projeler pj v-${p ? view : 'agac'}`);
    if (!p) {
      P = null;
      page.style.gridTemplateColumns = 'minmax(0, 1fr)';
      const box = h('section', 'panel cen');
      box.append(d('ph', h('h1', null, 'Projeler'), d('goal', 'Bir proje, bir klasördeki işi öğelere böler: her öğe kendi dalında, kendi ajanıyla yapılır; sen inceler ve kabul edersin.')), d('pj-empty', 'Henüz proje yok. Bir klasör seçip başla; istersen bir planlayıcı ajan işi senin için böler.'), d('row', btn('+ Yeni proje', 'primary', () => post({ op: 'newProject' }))));
      box.lastChild.style.padding = '0 14px';
      page.append(box);
      return page;
    }
    P = indexProject(p);
    if (!lastState) { lastState = {}; }
    lastState.redraw = () => { const e = F_draw(); if (e) { const root = document.getElementById('root'); root.replaceChildren(e); restore(); } };
    hideDrafts = view === 'akis' || view === 'harita';
    if (view !== 'inceleme') { backView = view; }
    page.append(...VIEWS[view]());
    restore(active, caret);
    return page;
  });

  /** A redraw from the page alone (a row opened, a box ticked), with the data it has. */
  function F_draw() {
    if (!D || !P) { return null; }
    const active = document.activeElement && document.activeElement.dataset ? document.activeElement.dataset.keep : '';
    const caret = active && typeof document.activeElement.selectionStart === 'number' ? document.activeElement.selectionStart : 0;
    const p = D.projects.find((x) => x.id === P.id);
    if (!p) { return null; }
    P = indexProject(p);
    const view = VIEWS[D.sel.view] ? D.sel.view : 'agac';
    const page = d(`projeler pj v-${view}`);
    hideDrafts = view === 'akis' || view === 'harita';
    page.append(...VIEWS[view]());
    restore(active, caret);
    return page;
  }
})();
